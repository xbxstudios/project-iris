//! Who may connect. Holds the QR token, which pairs one phone, the phone waiting for approval and the remembered phones.
//!
//! Only hashes of secrets are kept. The secrets are 256-bit random values, so a plain SHA-256 is enough.
use anyhow::Result;
use aws_lc_rs::{constant_time::verify_slices_are_equal, digest, rand};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tokio::sync::broadcast;
use ts_rs::TS;

pub const TOKEN_SECS: u64 = 300;
pub const APPROVAL_SECS: u64 = 120;
/// How often one QR token may ask. The iPhone's code scanner opens the link in a preview first, then Safari opens it again.
const ASKS: u8 = 5;
/// How long the certificate steps on the phone may take.
pub const SETUP_SECS: u64 = 1800;
pub const INSTALL_SECS: u64 = 1800;
const NAME_MAX: usize = 40;

pub(crate) type Hash = [u8; 32];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    id: String,
    name: String,
    hash: String,
    /// The same phone's Home Screen app. iOS keeps its cookies apart from Safari's, so it has a key of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    added: u64,
    last_seen: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub added: u64,
    pub last_seen: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub id: String,
    pub name: String,
    pub digits: String,
}

/// Given to the phone once its QR token was accepted, so only that phone can collect the approval.
#[derive(Debug)]
pub struct Ticket {
    pub secret: String,
    pub digits: String,
    pub approval: Approval,
}

#[derive(Debug, PartialEq)]
pub enum Claim {
    Waiting,
    Approved { credential: String, device: Device },
    Refused,
}

struct Pending {
    approval: Approval,
    ticket: Hash,
    expires: u64,
    decision: Option<bool>,
}

struct Token {
    hash: Hash,
    expires: u64,
    asks: u8,
}

#[derive(Default)]
struct Inner {
    token: Option<Token>,
    setup: Option<(Hash, u64)>,
    install: Option<(Hash, u64, String)>,
    pending: Option<Pending>,
    devices: Vec<Stored>,
}

pub struct Access {
    inner: Mutex<Inner>,
    file: Option<PathBuf>,
    revoked: broadcast::Sender<String>,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    rand::fill(&mut b).expect("the system random generator failed");
    b
}
/// 128 random bits as text.
pub(crate) fn secret() -> String {
    hex(&random::<16>())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub(crate) fn hash(s: &str) -> Hash {
    digest::digest(&digest::SHA256, s.as_bytes()).as_ref().try_into().unwrap()
}
pub(crate) fn same(a: &Hash, s: &str) -> bool {
    verify_slices_are_equal(a, &hash(s)).is_ok()
}
fn clean_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    match s.trim() {
        "" => "Phone".into(),
        t => t.into(),
    }
}

impl Access {
    /// `file: None` keeps everything in memory, for tests.
    pub fn open(file: Option<PathBuf>) -> Result<Self> {
        let devices = match file.as_ref().filter(|f| f.exists()) {
            Some(f) => serde_json::from_slice(&std::fs::read(f)?)?,
            None => vec![],
        };
        Ok(Self { inner: Mutex::new(Inner { devices, ..Default::default() }), file, revoked: broadcast::channel(16).0 })
    }

    /// Writes beside the real file first, so a crash cannot leave a half-written list.
    fn save(&self, i: &Inner) -> Result<()> {
        let Some(f) = &self.file else { return Ok(()) };
        let tmp = f.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&i.devices)?)?;
        Ok(std::fs::rename(tmp, f)?)
    }

    /// Makes a new QR token. The previous token and any phone still waiting stop working.
    pub fn issue_token(&self, now: u64) -> (String, u64) {
        let t = hex(&random::<16>());
        let mut i = self.inner.lock().unwrap();
        i.token = Some(Token { hash: hash(&t), expires: now + TOKEN_SECS, asks: ASKS });
        i.pending = None;
        (t, now + TOKEN_SECS)
    }
    pub fn cancel_token(&self) {
        self.inner.lock().unwrap().token = None;
    }
    /// The phone that scanned the code is at the certificate steps, which take longer than a code normally lives.
    pub fn extend_token(&self, now: u64) {
        if let Some(t) = self.inner.lock().unwrap().token.as_mut().filter(|t| now < t.expires) {
            t.expires = now + SETUP_SECS
        }
    }
    pub fn token_ok(&self, t: &str, now: u64) -> bool {
        self.inner.lock().unwrap().token.as_ref().is_some_and(|k| now < k.expires && same(&k.hash, t))
    }
    /// Whether the newest QR token can still be used.
    pub fn token_open(&self, now: u64) -> bool {
        self.inner.lock().unwrap().token.as_ref().is_some_and(|k| now < k.expires)
    }

    /// Setup tokens travel over plain HTTP and only unlock the public CA certificate, so they are kept apart.
    pub fn issue_setup_token(&self, now: u64) -> String {
        let t = hex(&random::<16>());
        self.inner.lock().unwrap().setup = Some((hash(&t), now + SETUP_SECS));
        t
    }
    pub fn setup_token_ok(&self, t: &str, now: u64) -> bool {
        self.inner.lock().unwrap().setup.as_ref().is_some_and(|(h, e)| now < *e && same(h, t))
    }

    /// The phone then waits for the user to approve it on the PC. The token stays until the user decides, so the same
    /// link can ask again from another browser. Only the newest request counts, and each has its own number.
    pub fn redeem(&self, token: &str, name: &str, now: u64) -> Option<Ticket> {
        let mut i = self.inner.lock().unwrap();
        let t = i.token.as_mut().filter(|t| now < t.expires && same(&t.hash, token))?;
        t.asks -= 1;
        if t.asks == 0 {
            i.token = None
        }
        let (secret, n) = (hex(&random::<32>()), u32::from_le_bytes(random()) % 10_000);
        let approval = Approval { id: hex(&random::<8>()), name: clean_name(name), digits: format!("{n:04}") };
        i.pending = Some(Pending {
            approval: approval.clone(),
            ticket: hash(&secret),
            expires: now + APPROVAL_SECS,
            decision: None,
        });
        Some(Ticket { secret, digits: approval.digits.clone(), approval })
    }
    pub fn ticket_ok(&self, ticket: &str, now: u64) -> bool {
        self.inner.lock().unwrap().pending.as_ref().is_some_and(|p| now < p.expires && same(&p.ticket, ticket))
    }
    pub fn pending(&self, now: u64) -> Option<Approval> {
        self.inner
            .lock()
            .unwrap()
            .pending
            .as_ref()
            .filter(|p| now < p.expires && p.decision.is_none())
            .map(|p| p.approval.clone())
    }
    /// The user's answer on the PC, which also uses up the QR token. False when that request is no longer open.
    pub fn decide(&self, id: &str, allow: bool, now: u64) -> bool {
        let mut i = self.inner.lock().unwrap();
        match i.pending.as_mut().filter(|p| p.approval.id == id && now < p.expires && p.decision.is_none()) {
            Some(p) => {
                p.decision = Some(allow);
                i.token = None;
                true
            }
            None => false,
        }
    }
    /// Asked by the waiting phone. Hands out the lasting credential exactly once. `known` is the credential it already has:
    /// a remembered phone keeps that one with its name, instead of being listed twice.
    pub fn claim(&self, ticket: &str, known: Option<&str>, now: u64) -> Result<Claim> {
        let mut i = self.inner.lock().unwrap();
        let Some(p) = i.pending.as_ref().filter(|p| now < p.expires && same(&p.ticket, ticket)) else {
            return Ok(Claim::Refused);
        };
        match p.decision {
            None => return Ok(Claim::Waiting),
            Some(false) => {
                i.pending = None;
                return Ok(Claim::Refused);
            }
            Some(true) => {}
        }
        let name = i.pending.take().unwrap().approval.name;
        if let Some((credential, n)) = known.and_then(|c| Some((c, holder(&i, c)?))) {
            i.devices[n].last_seen = now;
            self.save(&i)?;
            return Ok(Claim::Approved { credential: credential.into(), device: public(&i.devices[n]) });
        }
        let (id, secret) = (hex(&random::<8>()), hex(&random::<32>()));
        let d = Stored { id: id.clone(), name, hash: hex(&hash(&secret)), app: None, added: now, last_seen: now };
        i.devices.push(d.clone());
        if let Err(e) = self.save(&i) {
            i.devices.pop();
            return Err(e);
        }
        Ok(Claim::Approved { credential: format!("{id}.{secret}"), device: public(&d) })
    }

    /// Checks a remembered phone's credential.
    pub fn device(&self, credential: &str) -> Option<Device> {
        let i = self.inner.lock().unwrap();
        holder(&i, credential).map(|n| public(&i.devices[n]))
    }

    /// Lets a remembered phone pass its access on to its own Home Screen app. The newest link replaces older ones.
    pub fn issue_install(&self, id: &str, now: u64) -> String {
        let t = hex(&random::<16>());
        self.inner.lock().unwrap().install = Some((hash(&t), now + INSTALL_SECS, id.into()));
        t
    }
    pub fn install_ok(&self, t: &str, now: u64) -> bool {
        install_for(&self.inner.lock().unwrap(), t, now).is_some()
    }
    /// Uses up the link. The app's key belongs to the same phone, so revoking the phone ends both.
    pub fn redeem_install(&self, t: &str, now: u64) -> Result<Option<String>> {
        let mut i = self.inner.lock().unwrap();
        let Some(n) = install_for(&i, t, now) else { return Ok(None) };
        let secret = hex(&random::<32>());
        let old = i.devices[n].app.replace(hex(&hash(&secret)));
        if let Err(e) = self.save(&i) {
            i.devices[n].app = old;
            return Err(e);
        }
        i.install = None;
        Ok(Some(format!("{}.{secret}", i.devices[n].id)))
    }
    pub fn devices(&self) -> Vec<Device> {
        self.inner.lock().unwrap().devices.iter().map(public).collect()
    }
    pub fn seen(&self, id: &str, now: u64) -> Result<()> {
        self.edit(id, |d| d.last_seen = now)
    }
    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let n = clean_name(name);
        self.edit(id, |d| d.name = n)
    }
    fn edit(&self, id: &str, f: impl FnOnce(&mut Stored)) -> Result<()> {
        let mut i = self.inner.lock().unwrap();
        if let Some(d) = i.devices.iter_mut().find(|d| d.id == id) {
            f(d)
        }
        self.save(&i)
    }
    /// Forgets a phone and tells open connections to close.
    pub fn revoke(&self, id: &str) -> Result<()> {
        let mut i = self.inner.lock().unwrap();
        i.devices.retain(|d| d.id != id);
        // Close connections even if the disk write fails; the error still reaches the user.
        let _ = self.revoked.send(id.into());
        self.save(&i)
    }
    /// Forgets every phone, and whatever code, link or request was still open.
    pub fn revoke_all(&self) -> Result<()> {
        let mut i = self.inner.lock().unwrap();
        for d in std::mem::take(&mut *i).devices {
            let _ = self.revoked.send(d.id);
        }
        self.save(&i)
    }
    pub fn on_revoke(&self) -> broadcast::Receiver<String> {
        self.revoked.subscribe()
    }
}

/// The remembered phone that a credential belongs to, also as its Home Screen app.
fn holder(i: &Inner, credential: &str) -> Option<usize> {
    let (id, secret) = credential.split_once('.')?;
    let n = i.devices.iter().position(|d| d.id == id)?;
    let (d, given) = (&i.devices[n], hex(&hash(secret)));
    [Some(&d.hash), d.app.as_ref()]
        .into_iter()
        .flatten()
        .any(|h| verify_slices_are_equal(given.as_bytes(), h.as_bytes()).is_ok())
        .then_some(n)
}
fn install_for(i: &Inner, t: &str, now: u64) -> Option<usize> {
    let (_, _, id) = i.install.as_ref().filter(|(h, e, _)| now < *e && same(h, t))?;
    i.devices.iter().position(|d| d.id == *id)
}
fn public(d: &Stored) -> Device {
    Device { id: d.id.clone(), name: d.name.clone(), added: d.added, last_seen: d.last_seen }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paired(a: &Access) -> String {
        let (t, _) = a.issue_token(0);
        let k = a.redeem(&t, "Phone", 1).unwrap();
        assert!(a.decide(&k.approval.id, true, 2));
        match a.claim(&k.secret, None, 3).unwrap() {
            Claim::Approved { credential, .. } => credential,
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn token_expires_and_a_new_one_replaces_it() {
        let a = Access::open(None).unwrap();
        let (t, end) = a.issue_token(100);
        assert!(a.token_ok(&t, 100) && !a.token_ok(&t, end) && !a.token_ok("", 100));
        assert!(a.redeem(&t, "x", end).is_none(), "expired");
        assert!(a.redeem(&t, "x", 101).is_some());
        let (old, _) = a.issue_token(200);
        let (new, _) = a.issue_token(200);
        assert!(!a.token_ok(&old, 201) && a.token_ok(&new, 201), "a new code replaces the old one");
    }

    #[test]
    fn a_link_can_ask_again_until_the_user_decides() {
        for allow in [true, false] {
            let a = Access::open(None).unwrap();
            let (t, _) = a.issue_token(0);
            let preview = a.redeem(&t, "x", 1).unwrap();
            let safari = a.redeem(&t, "x", 2).unwrap();
            assert_eq!(a.pending(2).unwrap(), safari.approval, "the newest one is shown");
            assert!(
                !a.decide(&preview.approval.id, true, 3),
                "an answer to the old number does not count for the new one"
            );
            assert_eq!(a.claim(&preview.secret, None, 3).unwrap(), Claim::Refused);
            assert!(a.token_open(3) && a.decide(&safari.approval.id, allow, 3));
            assert!(!a.token_open(4) && !a.token_ok(&t, 4) && a.redeem(&t, "x", 4).is_none(), "used up");
            assert_eq!(matches!(a.claim(&safari.secret, None, 4).unwrap(), Claim::Approved { .. }), allow);
        }
    }

    #[test]
    fn a_link_cannot_ask_without_end() {
        let a = Access::open(None).unwrap();
        let (t, _) = a.issue_token(0);
        for _ in 0..ASKS {
            assert!(a.redeem(&t, "x", 1).is_some());
        }
        assert!(a.redeem(&t, "x", 1).is_none() && !a.token_open(1));
        assert!(a.pending(1).is_some(), "the last request can still be allowed");
    }

    #[test]
    fn certificate_steps_give_a_code_more_time_but_no_second_life() {
        let a = Access::open(None).unwrap();
        let (t, end) = a.issue_token(0);
        a.extend_token(10);
        assert!(a.token_ok(&t, end + 1) && !a.token_ok(&t, 10 + SETUP_SECS));
        let k = a.redeem(&t, "x", end + 1).unwrap();
        assert!(a.decide(&k.approval.id, true, end + 1));
        a.extend_token(end + 2);
        assert!(!a.token_ok(&t, end + 3), "a used code stays used");
        let (t, end) = a.issue_token(0);
        a.extend_token(end);
        assert!(!a.token_ok(&t, end), "an expired code stays expired");
    }

    #[test]
    fn nothing_is_granted_without_approval() {
        let a = Access::open(None).unwrap();
        let (t, _) = a.issue_token(0);
        let k = a.redeem(&t, "x", 0).unwrap();
        assert_eq!(a.claim(&k.secret, None, 1).unwrap(), Claim::Waiting);
        assert_eq!(a.claim("someone else", None, 1).unwrap(), Claim::Refused);
        assert!(!a.decide("wrong id", true, 1));
        assert!(a.decide(&k.approval.id, false, 1));
        assert!(!a.decide(&k.approval.id, true, 1), "a rejection cannot be turned around");
        assert_eq!(a.claim(&k.secret, None, 2).unwrap(), Claim::Refused);
        assert!(a.devices().is_empty());
        let (t, _) = a.issue_token(10);
        let k = a.redeem(&t, "x", 10).unwrap();
        assert!(!a.decide(&k.approval.id, true, 10 + APPROVAL_SECS), "too late");
        assert_eq!(a.claim(&k.secret, None, 10 + APPROVAL_SECS).unwrap(), Claim::Refused);
    }

    #[test]
    fn credential_is_handed_out_once_and_revocable() {
        let a = Access::open(None).unwrap();
        let mut gone = a.on_revoke();
        let c = paired(&a);
        let id = a.device(&c).unwrap().id;
        assert!(
            a.device(&format!("{id}.{}", "0".repeat(64))).is_none()
                && a.device(&id).is_none()
                && a.device("").is_none()
        );
        a.revoke(&id).unwrap();
        assert!(a.device(&c).is_none());
        assert_eq!(gone.try_recv().unwrap(), id);
    }

    #[test]
    fn forgetting_everyone_leaves_nothing_open() {
        let a = Access::open(None).unwrap();
        let mut gone = a.on_revoke();
        let phones = [paired(&a), paired(&a)];
        let ids = phones.each_ref().map(|c| a.device(c).unwrap().id);
        let link = a.issue_install(&ids[0], 0);
        let (t, _) = a.issue_token(0);
        let k = a.redeem(&t, "x", 1).unwrap();
        a.revoke_all().unwrap();
        assert!(a.devices().is_empty() && phones.iter().all(|c| a.device(c).is_none()));
        assert_eq!([gone.try_recv().unwrap(), gone.try_recv().unwrap()], ids);
        assert!(!a.token_ok(&t, 2) && !a.install_ok(&link, 2) && a.pending(2).is_none());
        assert_eq!(a.claim(&k.secret, None, 2).unwrap(), Claim::Refused);
    }

    #[test]
    fn remembered_across_restarts_without_storing_the_secret() {
        let dir = std::env::temp_dir().join(format!("iris-test-{}", hex(&random::<6>())));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("devices.json");
        let c = paired(&Access::open(Some(f.clone())).unwrap());
        assert!(!std::fs::read_to_string(&f).unwrap().contains(c.split_once('.').unwrap().1));
        let a = Access::open(Some(f.clone())).unwrap();
        let id = a.device(&c).unwrap().id;
        a.rename(&id, "  Studio\n phone ").unwrap();
        assert_eq!(Access::open(Some(f)).unwrap().devices()[0].name, "Studio phone");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn home_screen_app_gets_its_own_key_to_the_same_phone() {
        let a = Access::open(None).unwrap();
        let c = paired(&a);
        let id = a.device(&c).unwrap().id;
        let t = a.issue_install(&id, 10);
        assert!(a.install_ok(&t, 11) && !a.install_ok(&t, 10 + INSTALL_SECS) && !a.install_ok("", 11));
        assert!(!a.token_ok(&t, 11) && !a.setup_token_ok(&t, 11) && a.device(&t).is_none(), "opens nothing else");
        assert!(a.redeem_install(&t, 10 + INSTALL_SECS).unwrap().is_none(), "expired");
        let app = a.redeem_install(&t, 11).unwrap().unwrap();
        assert!(a.redeem_install(&t, 12).unwrap().is_none(), "single use");
        assert!(
            app != c && a.device(&app).unwrap().id == id && a.device(&c).unwrap().id == id && a.devices().len() == 1
        );
        let next = a.redeem_install(&a.issue_install(&id, 20), 21).unwrap().unwrap();
        assert!(a.device(&app).is_none() && a.device(&next).is_some(), "installing again replaces the old key");
        let late = a.issue_install(&id, 30);
        a.revoke(&id).unwrap();
        assert!(
            a.device(&next).is_none()
                && a.device(&c).is_none()
                && !a.install_ok(&late, 31)
                && a.redeem_install(&late, 31).unwrap().is_none()
        );
    }

    #[test]
    fn setup_token_opens_nothing_else() {
        let a = Access::open(None).unwrap();
        let s = a.issue_setup_token(0);
        assert!(a.setup_token_ok(&s, 1) && !a.token_ok(&s, 1) && a.redeem(&s, "x", 1).is_none());
        let (t, _) = a.issue_token(0);
        assert!(!a.setup_token_ok(&t, 1));
    }

    #[test]
    fn a_remembered_phone_pairs_again_without_a_second_entry() {
        let a = Access::open(None).unwrap();
        let mine = paired(&a);
        let id = mine.split('.').next().unwrap().to_string();
        a.rename(&id, "Desk").unwrap();
        let again = |known: Option<&str>| {
            let k = a.redeem(&a.issue_token(10).0, "iPhone", 11).unwrap();
            // Knowing a credential replaces neither the code nor the answer on the PC.
            assert_eq!(a.claim(&k.secret, known, 12).unwrap(), Claim::Waiting);
            assert!(a.decide(&k.approval.id, true, 12));
            match a.claim(&k.secret, known, 13).unwrap() {
                Claim::Approved { credential, .. } => credential,
                c => panic!("{c:?}"),
            }
        };
        assert_eq!(again(Some(&mine)), mine);
        let d = a.devices();
        assert_eq!((d.len(), d[0].name.as_str(), d[0].last_seen), (1, "Desk", 13));
        // The right phone with a wrong key, and a phone that was removed, are new ones.
        assert_ne!(again(Some(&format!("{id}.00"))), mine);
        assert_eq!(a.devices().len(), 2);
        a.revoke(&id).unwrap();
        assert_ne!(again(Some(&mine)), mine);
        assert!(a.device(&mine).is_none() && a.devices().len() == 2);
    }
}
