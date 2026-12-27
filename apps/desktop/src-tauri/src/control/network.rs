//! Where phones reach this PC: addresses, certificates, the QR code and the firewall.
use super::{
    settings::Via,
    state::{Code, Steps},
    Control, Input,
};
use crate::system;
use anyhow::Result;
use iris_core::{net, qr_svg, tailscale, unix_now, APP_NAME, CERT_PORT, HTTPS_PORT};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

fn same(a: &[SocketAddr], b: &[SocketAddr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}
/// Never happened, or longer ago than this.
fn older(t: Option<Instant>, secs: u64) -> bool {
    t.is_none_or(|t| t.elapsed() > Duration::from_secs(secs))
}
/// Where to listen, and the names Tailscale's certificate is for. Leave out a way that is off or has no certificate yet.
fn addresses(lan: Option<Ipv4Addr>, tailscale: Option<&tailscale::Status>) -> (Vec<SocketAddr>, Vec<String>) {
    let mut addrs: Vec<SocketAddr> = lan.map(|ip| (ip, HTTPS_PORT).into()).into_iter().collect();
    let mut names = vec![];
    if let Some(tailscale::Status::Ready { name, ip, .. }) = tailscale {
        addrs.push((*ip, HTTPS_PORT).into());
        names.push(name.clone());
    }
    (addrs, names)
}
/// Nothing new to expect from Tailscale soon. While the first phone is set up, its arrival still counts.
fn settled(tailscale: Option<&tailscale::Status>, first: bool) -> bool {
    matches!(tailscale, Some(tailscale::Status::Ready { phone, .. }) if *phone || !first)
}
/// The host and port in the QR code. Without a choice Tailscale comes first.
fn code_host(
    bound: &[SocketAddr],
    lan: Option<Ipv4Addr>,
    tailscale: Option<&tailscale::Status>,
    prefer: Option<Via>,
) -> Option<(String, Via)> {
    let ts = bound.iter().find(|a| matches!(a.ip(), IpAddr::V4(v) if net::is_tailscale(v)));
    let ts = ts.and_then(|a| match tailscale {
        Some(tailscale::Status::Ready { name, .. }) => Some((format!("{name}:{}", a.port()), Via::Tailscale)),
        _ => None,
    });
    let local = bound.iter().find(|a| Some(a.ip()) == lan.map(Into::into)).map(|a| (a.to_string(), Via::Local));
    // The chosen way counts even while it is not ready, instead of silently using the other one.
    match prefer {
        Some(Via::Tailscale) => ts,
        Some(Via::Local) => local,
        None => ts.or(local),
    }
}

impl Control {
    /// Follows changing addresses, and keeps certificates fresh.
    pub(super) fn network(&mut self) {
        if let Some(port) = self.test {
            self.lan = Some(Ipv4Addr::LOCALHOST);
            if self.set.local && self.bound.is_empty() {
                self.open(vec![(Ipv4Addr::LOCALHOST, port).into()], vec![])
            }
            return self.offer_steps();
        }
        self.lan = net::lan_ip();
        // The first question already says whether Tailscale is here. Asking for its state publishes nothing.
        if self.set.tailscale || !self.set.set_up() || self.again.is_some() {
            let first = self.access.devices().is_empty() || self.again.is_some();
            let ready = settled(self.tailscale.as_ref(), first);
            if older(self.asked_tailscale, if ready { 60 } else { 5 }) {
                self.asked_tailscale = Some(Instant::now());
                let tx = self.tx.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let _ = tx.send(Input::Tailscale(tailscale::status()));
                });
            }
        }
        if self.set.tailscale {
            if let Some(tailscale::Status::Ready { name, .. }) = &self.tailscale {
                // Tailscale renews by itself; asking twice a day picks the new certificate up.
                if !self.fetching && self.blocked.is_none() && older(self.certificate, 12 * 3600) {
                    self.fetching = true;
                    let (tx, name) = (self.tx.clone(), name.clone());
                    tauri::async_runtime::spawn_blocking(move || {
                        let r = tailscale::certificate(&name);
                        let _ = tx.send(Input::Certificate(name, r));
                    });
                }
            }
        }
        let (addrs, names) = addresses(
            self.lan.filter(|_| self.set.local),
            self.tailscale.as_ref().filter(|_| self.set.tailscale && self.certificate.is_some()),
        );
        let stale =
            self.set.local && self.lan.is_some() && (self.issued_for != self.lan || older(self.issued, 24 * 3600));
        if self.blocked.is_none() && (stale || !same(&addrs, &self.bound)) {
            self.open(addrs, names)
        }
        self.offer_steps();
    }
    fn open(&mut self, addrs: Vec<SocketAddr>, names: Vec<String>) {
        if self.set.local {
            if let Some(ip) = self.lan {
                match self.ca.issue(&[ip]) {
                    Ok(k) => {
                        self.certs.set_local(k);
                        (self.issued_for, self.issued) = (Some(ip), Some(Instant::now()));
                    }
                    Err(e) => {
                        self.blocked = Some(format!("The certificate could not be made. {e:#}"));
                        return;
                    }
                }
            }
        }
        match self.server.listen(&addrs, &names) {
            Ok(_) => {
                if !same(&addrs, &self.bound) {
                    self.code = None
                }
                self.bound = addrs;
            }
            Err(e) => {
                self.bound.clear();
                self.blocked = Some(format!(
                    "{APP_NAME} can’t open its phone connection: {e:#}. Another program may be using it."
                ));
            }
        }
    }
    /// The certificate and its page only exist while the steps are on screen.
    pub(super) fn offer_steps(&mut self) {
        let now = unix_now();
        let port = if self.test.is_some() { 0 } else { CERT_PORT };
        // The steps end on the secure page, so that has to be there.
        let at = self.lan.filter(|_| self.steps_open).and_then(|ip| self.bound.iter().find(|a| a.ip() == ip).copied());
        let Some(https) = at else {
            if self.steps.take().is_some() {
                let _ = self.server.offer_certificate(None, "", None);
                self.access.cancel_token();
            }
            return;
        };
        // A new code would end the request that is waiting for an answer.
        if self.access.pending(now).is_some() {
            return;
        }
        let ip = https.ip();
        let open = now + 5 < self.steps_until && self.access.token_open(now);
        if open && self.steps.as_ref().is_some_and(|s| s.url.contains(&format!("//{ip}:"))) {
            return;
        }
        match self.server.offer_certificate(Some((ip, port).into()), &self.ca.name, Some(https)) {
            Ok(Some(at)) => {
                let setup = self.access.issue_setup_token(now);
                let (token, expires) = self.access.issue_token(now);
                let url = format!("http://{at}/start/{setup}#{token}");
                self.steps = Some(Steps {
                    qr: qr_svg(&url),
                    url,
                    by_hand: qr_svg(&format!("http://{at}/ca/{setup}")),
                    name: self.ca.name.clone(),
                    opened: false,
                });
                (self.steps_until, self.code) = (expires, None);
            }
            Ok(None) => {}
            Err(e) => {
                self.steps_open = false;
                self.problem = Some(format!("The certificate can’t be offered to the phone: {e:#}."));
            }
        }
    }
    pub(super) fn renew_code(&mut self) {
        let now = unix_now();
        if self.steps_open {
            return;
        }
        if self.access.token_open(now) && self.code.as_ref().is_some_and(|c| now + 5 < c.expires) {
            return;
        }
        // Nothing is shown while the chosen way is not ready.
        let Some((host, via)) = code_host(&self.bound, self.lan, self.tailscale.as_ref(), self.set.prefer) else {
            self.code = None;
            return;
        };
        let (token, expires) = self.access.issue_token(now);
        let url = format!("https://{host}/pair/{token}");
        self.code = Some(Code { qr: qr_svg(&url), url, via, expires });
    }
    pub(super) fn certificate_came(&mut self, name: String, r: Result<rustls::sign::CertifiedKey>) {
        self.fetching = false;
        match r {
            Ok(k) => {
                self.certs.set_tailscale(&name, k);
                self.certificate = Some(Instant::now());
                self.blocked = None;
                self.network();
            }
            Err(e) => self.blocked = Some(format!("Tailscale didn’t provide a certificate. {e:#}")),
        }
    }
    /// Starts over after a problem.
    pub(super) fn retry(&mut self) {
        (self.problem, self.blocked) = (None, None);
        self.bound.clear();
        self.asked_tailscale = None;
        let _ = self.server.listen(&[], &[]);
        self.network();
    }
    pub(super) fn allow_firewall(&mut self) {
        if !self.allowing {
            self.allowing = true;
            let (tx, w) = (self.tx.clone(), self.window());
            std::thread::spawn(move || {
                let _ = tx.send(Input::Firewall(system::firewall_ask(w)));
            });
        }
    }
    pub(super) fn firewall_done(&mut self, r: Result<bool>) {
        self.allowing = false;
        if let Err(e) = r {
            self.problem = Some(format!("{e:#}"));
        }
        self.firewall_blocks = system::firewall_blocks();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LAN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);
    const TS: Ipv4Addr = Ipv4Addr::new(100, 100, 1, 2);
    fn ready() -> tailscale::Status {
        tailscale::Status::Ready { name: "pc.tail.ts.net".into(), ip: TS, phone: false }
    }
    #[test]
    fn listens_only_on_the_ways_that_are_ready() {
        let (lan, ts) = (SocketAddr::from((LAN, HTTPS_PORT)), SocketAddr::from((TS, HTTPS_PORT)));
        assert_eq!(addresses(Some(LAN), None), (vec![lan], vec![]));
        assert_eq!(addresses(None, Some(&ready())), (vec![ts], vec!["pc.tail.ts.net".into()]));
        assert_eq!(addresses(Some(LAN), Some(&ready())).0, [lan, ts]);
        assert_eq!(addresses(Some(LAN), Some(&tailscale::Status::Stopped)), (vec![lan], vec![]));
        assert_eq!(addresses(None, None), (vec![], vec![]));
    }
    #[test]
    fn the_order_of_addresses_does_not_matter() {
        let [a, b] = [LAN, TS].map(|ip| SocketAddr::from((ip, 1)));
        assert!(same(&[a, b], &[b, a]) && same(&[], &[]));
        assert!(!same(&[a], &[a, b]) && !same(&[a], &[b]));
    }
    #[test]
    fn the_code_never_shows_another_way_than_the_chosen_one() {
        let bound = [LAN, TS].map(|ip| SocketAddr::from((ip, 8443)));
        let ready = ready();
        let host = |bound: &[SocketAddr], prefer| code_host(bound, Some(LAN), Some(&ready), prefer);
        let (ts, local) = (("pc.tail.ts.net:8443".into(), Via::Tailscale), ("192.168.1.20:8443".into(), Via::Local));
        assert_eq!(host(&bound, None), Some(ts.clone()));
        assert_eq!(host(&bound, Some(Via::Tailscale)), Some(ts));
        assert_eq!(host(&bound, Some(Via::Local)), Some(local.clone()));
        assert_eq!(host(&bound[..1], None), Some(local));
        assert_eq!(host(&bound[..1], Some(Via::Tailscale)), None);
        assert_eq!(host(&bound[1..], Some(Via::Local)), None);
        // The certificate is for the name, so without one there is no address to show.
        assert_eq!(code_host(&bound, Some(LAN), None, Some(Via::Tailscale)), None);
        // The PC moved to another network and does not listen there yet.
        assert_eq!(code_host(&bound, Some(Ipv4Addr::new(10, 0, 0, 5)), None, None), None);
    }
    #[test]
    fn asks_often_only_while_something_is_missing() {
        let phone = tailscale::Status::Ready { name: "pc".into(), ip: TS, phone: true };
        assert!(settled(Some(&ready()), false) && settled(Some(&phone), true));
        assert!(!settled(Some(&ready()), true) && !settled(None, false));
        assert!(!settled(Some(&tailscale::Status::NoHttps { name: "pc".into(), phone: true }), false));
    }
    #[test]
    fn what_never_happened_is_due() {
        assert!(older(None, 60) && !older(Some(Instant::now()), 60));
        assert!(Instant::now().checked_sub(Duration::from_secs(61)).is_none_or(|t| older(Some(t), 60)));
    }
}
