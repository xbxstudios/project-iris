//! The local certificate authority made for this install, and choosing which certificate to show a phone.
use anyhow::{anyhow, Result};
use rcgen::*;
use rustls::{pki_types::*, server::*, sign::CertifiedKey};
use std::{net::Ipv4Addr, path::Path, sync::{Arc, RwLock}};
use windows::Win32::{Foundation::*, Security::Cryptography::*};

/// Encrypts for the current Windows user, so a copied file is useless elsewhere.
fn dpapi(data: &[u8], seal: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as _ };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal { CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?; }
        else { CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?; }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Ok(v)
    }
}
fn days(n: i64) -> time::OffsetDateTime { time::OffsetDateTime::now_utc() + time::Duration::days(n) }

pub struct LocalCa { pub der: Vec<u8>, pub name: String, issuer: Issuer<'static, KeyPair> }

impl LocalCa {
    /// Loads this install's authority, or makes it on first use.
    pub fn open(dir: &Path) -> Result<Self> {
        let (kf, cf) = (dir.join("ca.key.dpapi"), dir.join("ca.cer"));
        if !kf.exists() || !cf.exists() {
            std::fs::create_dir_all(dir)?;
            let (key, der) = Self::create()?;
            std::fs::write(&kf, dpapi(key.serialize_pem().as_bytes(), true)?)?;
            std::fs::write(&cf, der)?;
        }
        let der = std::fs::read(&cf)?;
        let key = KeyPair::from_pem(&String::from_utf8(dpapi(&std::fs::read(&kf)?, false)?)?)?;
        let issuer = Issuer::from_ca_cert_der(&CertificateDer::from(der.clone()), key)?;
        Ok(Self { name: Self::common_name(&der)?, der, issuer })
    }

    fn create() -> Result<(KeyPair, Vec<u8>)> {
        let key = KeyPair::generate()?;
        let mut id = [0u8; 3];
        aws_lc_rs::rand::fill(&mut id).map_err(|_| anyhow!("no randomness"))?;
        let mut p = CertificateParams::default();
        p.distinguished_name = DistinguishedName::new();
        p.distinguished_name.push(DnType::CommonName, format!("{} Local CA {:02X}{:02X}{:02X}", crate::APP_NAME, id[0], id[1], id[2]));
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        (p.not_before, p.not_after) = (days(-1), days(3650));
        // Even if this key leaked, it could only vouch for private network addresses. The DNS entry matters:
        // without one, the authority would be allowed to vouch for every website.
        let net = |a, b, c, d, n| GeneralSubtree::IpAddress(CidrSubnet::from_v4_prefix([a, b, c, d], n));
        p.name_constraints = Some(NameConstraints {
            permitted_subtrees: vec![net(10, 0, 0, 0, 8), net(172, 16, 0, 0, 12), net(192, 168, 0, 0, 16), net(127, 0, 0, 0, 8), GeneralSubtree::DnsName("iris.invalid".into())],
            excluded_subtrees: vec![],
        });
        let c = p.self_signed(&key)?;
        Ok((key, c.der().to_vec()))
    }

    fn common_name(der: &[u8]) -> Result<String> {
        // The name is ASCII inside the certificate: "<app> Local CA XXXXXX".
        let mark = format!("{} Local CA ", crate::APP_NAME);
        let at = der.windows(mark.len()).position(|w| w == mark.as_bytes()).ok_or_else(|| anyhow!("unexpected certificate"))?;
        Ok(String::from_utf8_lossy(&der[at..at + mark.len() + 6]).into_owned())
    }

    /// A fresh server certificate for the PC's current addresses. Made in memory, so a changed address just needs a new one.
    pub fn issue(&self, ips: &[Ipv4Addr]) -> Result<CertifiedKey> {
        let key = KeyPair::generate()?;
        let mut p = CertificateParams::default();
        p.distinguished_name = DistinguishedName::new();
        p.distinguished_name.push(DnType::CommonName, format!("{} PC", crate::APP_NAME));
        p.subject_alt_names = ips.iter().map(|i| SanType::IpAddress((*i).into())).collect();
        (p.not_before, p.not_after) = (days(-1), days(60));
        p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        p.use_authority_key_identifier_extension = true;
        let leaf = p.signed_by(&key, &self.issuer)?;
        let sk = rustls::crypto::aws_lc_rs::sign::any_supported_type(&PrivateKeyDer::try_from(key.serialize_der()).map_err(|e| anyhow!(e))?)?;
        Ok(CertifiedKey::new(vec![leaf.der().clone(), CertificateDer::from(self.der.clone())], sk))
    }
}

/// Shows the Tailscale certificate to phones that ask for the Tailscale name, and the local one to everybody else.
#[derive(Debug, Default)]
pub struct Certificates { local: RwLock<Option<Arc<CertifiedKey>>>, tailscale: RwLock<Option<(String, Arc<CertifiedKey>)>> }

impl Certificates {
    pub fn set_local(&self, k: CertifiedKey) { *self.local.write().unwrap() = Some(k.into()) }
    pub fn set_tailscale(&self, name: &str, k: CertifiedKey) { *self.tailscale.write().unwrap() = Some((name.into(), k.into())) }
    fn pick(&self, name: Option<&str>) -> Option<Arc<CertifiedKey>> {
        if let (Some((n, k)), Some(asked)) = (&*self.tailscale.read().unwrap(), name) { if asked.eq_ignore_ascii_case(n) { return Some(k.clone()) } }
        self.local.read().unwrap().clone()
    }
}
impl ResolvesServerCert for Certificates {
    fn resolve(&self, h: ClientHello) -> Option<Arc<CertifiedKey>> { self.pick(h.server_name()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(n: &str) -> std::path::PathBuf { std::env::temp_dir().join(format!("iris-ca-{n}-{}", std::process::id())) }

    #[test]
    fn authority_is_unique_per_install_kept_and_sealed() {
        let (a, b) = (temp("a"), temp("b"));
        let first = LocalCa::open(&a).unwrap();
        assert_eq!(first.der, LocalCa::open(&a).unwrap().der, "kept across restarts");
        let other = LocalCa::open(&b).unwrap();
        assert!(first.der != other.der && first.name != other.name && first.name.contains(crate::APP_NAME));
        let raw = std::fs::read(a.join("ca.key.dpapi")).unwrap();
        assert!(!raw.windows(7).any(|w| w == b"PRIVATE"), "the key must not be readable on disk");
        for d in [a, b] { std::fs::remove_dir_all(d).unwrap(); }
    }

    #[test]
    fn right_certificate_for_each_name() {
        let d = temp("pick");
        let ca = LocalCa::open(&d).unwrap();
        let c = Certificates::default();
        assert!(c.pick(None).is_none());
        c.set_local(ca.issue(&["192.168.1.2".parse().unwrap()]).unwrap());
        c.set_tailscale("pc.example.ts.net", ca.issue(&[]).unwrap());
        let (l, t) = (c.pick(None).unwrap(), c.pick(Some("PC.example.ts.net")).unwrap());
        assert!(!Arc::ptr_eq(&l, &t) && Arc::ptr_eq(&l, &c.pick(Some("other.example")).unwrap()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
