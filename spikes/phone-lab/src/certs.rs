//! Per-install local CA plus the Tailscale certificate, chosen by the name the client asks for.
use anyhow::Result;
use rcgen::*;
use std::{net::{IpAddr, Ipv4Addr}, path::PathBuf, sync::Arc};
use rustls::{pki_types::*, server::*, sign::CertifiedKey};
use windows::Win32::{Foundation::*, Security::Cryptography::*};

pub fn home() -> PathBuf { let p = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("IrisSpike"); std::fs::create_dir_all(&p).unwrap(); p }
fn dpapi(d: &[u8], seal: bool) -> Result<Vec<u8>> { unsafe {
    let i = CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as _ }; let mut o = CRYPT_INTEGER_BLOB::default();
    if seal { CryptProtectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o)?; } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o)?; }
    let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = LocalFree(Some(HLOCAL(o.pbData as _))); Ok(v)
} }
pub struct Local { pub ca_der: Vec<u8>, pub fingerprint: String, pub key: Arc<CertifiedKey> }
fn days(n: i64) -> time::OffsetDateTime { time::OffsetDateTime::now_utc() + time::Duration::days(n) }

pub fn local(ips: &[IpAddr]) -> Result<Local> {
    let (kf, cf) = (home().join("ca.key.dpapi"), home().join("ca.pem"));
    if !kf.exists() || !cf.exists() {
        let key = KeyPair::generate()?; let mut p = CertificateParams::default();
        let mut id = [0u8; 3]; aws_lc_rs::rand::fill(&mut id).unwrap();
        p.distinguished_name.push(DnType::CommonName, format!("Iris Spike Local CA {:02X}{:02X}{:02X}", id[0], id[1], id[2]));
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0)); p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        p.not_before = days(-1); p.not_after = days(90);
        // Even if this key leaked, it could only vouch for private network addresses.
        let net = |a, b, c, d, n| GeneralSubtree::IpAddress(CidrSubnet::from_v4_prefix([a, b, c, d], n));
        p.name_constraints = Some(NameConstraints { permitted_subtrees: vec![net(10, 0, 0, 0, 8), net(172, 16, 0, 0, 12), net(192, 168, 0, 0, 16), GeneralSubtree::DnsName("iris.local".into())], excluded_subtrees: vec![] });
        let c = p.self_signed(&key)?;
        std::fs::write(&kf, dpapi(key.serialize_pem().as_bytes(), true)?)?; std::fs::write(&cf, c.pem())?;
    }
    let pem = std::fs::read_to_string(&cf)?; let key = KeyPair::from_pem(&String::from_utf8(dpapi(&std::fs::read(&kf)?, false)?)?)?;
    let ca_der = CertificateDer::from(rustls_pemfile::certs(&mut pem.as_bytes()).next().unwrap()?.to_vec());
    let issuer = Issuer::from_ca_cert_der(&ca_der, key)?;
    let lk = KeyPair::generate()?; let mut p = CertificateParams::default();
    p.distinguished_name.push(DnType::CommonName, "Iris Spike PC");
    p.subject_alt_names = ips.iter().map(|i| SanType::IpAddress(*i)).collect(); p.not_before = days(-1); p.not_after = days(60);
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature]; p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth]; p.use_authority_key_identifier_extension = true;
    let leaf = p.signed_by(&lk, &issuer)?;
    let sk = rustls::crypto::aws_lc_rs::sign::any_supported_type(&PrivateKeyDer::try_from(lk.serialize_der()).unwrap())?;
    let fp = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &ca_der);
    let fingerprint = fp.as_ref().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
    Ok(Local { ca_der: ca_der.to_vec(), fingerprint, key: Arc::new(CertifiedKey::new(vec![leaf.der().clone(), ca_der.clone()], sk)) })
}
pub fn tailscale() -> Result<(String, Ipv4Addr, Arc<CertifiedKey>)> {
    let ts = |a: &[&str]| -> Result<Vec<u8>> { let o = std::process::Command::new("tailscale").args(a).output()?; anyhow::ensure!(o.status.success(), "tailscale {}: {}", a[0], String::from_utf8_lossy(&o.stderr)); Ok(o.stdout) };
    let s: serde_json::Value = serde_json::from_slice(&ts(&["status", "--json"])?)?;
    let name = s["CertDomains"][0].as_str().ok_or(anyhow::anyhow!("HTTPS certificates are off in this tailnet"))?.to_string();
    let ip = String::from_utf8(ts(&["ip", "-4"])?)?.trim().parse()?;
    let pem = ts(&["cert", "--cert-file", "-", "--key-file", "-", &name])?; // stays in memory, never on disk
    let certs = rustls_pemfile::certs(&mut &pem[..]).collect::<std::result::Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut &pem[..])?.ok_or(anyhow::anyhow!("no key"))?;
    Ok((name, ip, Arc::new(CertifiedKey::new(certs, rustls::crypto::aws_lc_rs::sign::any_supported_type(&key)?))))
}
#[derive(Debug)] pub struct Pick { pub local: Arc<CertifiedKey>, pub ts: Option<(String, Arc<CertifiedKey>)> }
impl ResolvesServerCert for Pick { fn resolve(&self, h: ClientHello) -> Option<Arc<CertifiedKey>> {
    match (&self.ts, h.server_name()) { (Some((n, k)), Some(s)) if s.eq_ignore_ascii_case(n) => Some(k.clone()), _ => Some(self.local.clone()) }
} }
