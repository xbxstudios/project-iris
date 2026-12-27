//! Finds Tailscale on this PC and uses its HTTPS certificate. The private key stays in memory.
use anyhow::{anyhow, ensure, Result};
use serde::Serialize;
use serde_json::Value;
use std::{net::Ipv4Addr, process::Command};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(rename = "Tailscale")]
pub enum Status {
    NotInstalled,
    SignedOut,
    Stopped,
    NoHttps { name: String },
    Ready { name: String, ip: Ipv4Addr },
}

fn call(exe: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c.args(args).output()
}
fn run(args: &[&str]) -> Result<Vec<u8>> {
    // The usual place is tried too, for a program that started with a shorter search path.
    let usual = if cfg!(windows) { r"C:\Program Files\Tailscale\tailscale.exe" } else { "/usr/bin/tailscale" };
    let o = call("tailscale", args).or_else(|_| call(usual, args))?;
    ensure!(o.status.success(), "Tailscale said: {}", String::from_utf8_lossy(&o.stderr).trim());
    Ok(o.stdout)
}

/// Can take a second or more, so call it off the UI thread.
pub fn status() -> Status {
    match run(&["status", "--json"]) {
        Ok(j) => serde_json::from_slice(&j).map_or(Status::Stopped, |v| parse(&v)),
        Err(e) if e.downcast_ref::<std::io::Error>().is_some() => Status::NotInstalled,
        Err(_) => Status::Stopped,
    }
}

fn parse(v: &Value) -> Status {
    match v["BackendState"].as_str() {
        Some("Running") => {}
        Some("NeedsLogin" | "NeedsMachineAuth") => return Status::SignedOut,
        _ => return Status::Stopped,
    }
    let me = v["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.').to_string();
    let ip = v["Self"]["TailscaleIPs"].as_array().into_iter().flatten().find_map(|x| x.as_str()?.parse().ok());
    match (v["CertDomains"][0].as_str(), ip) {
        (Some(name), Some(ip)) => Status::Ready { name: name.into(), ip },
        _ => Status::NoHttps { name: me },
    }
}

/// Asks Tailscale for the certificate. The first call publishes the machine name in public certificate logs,
/// so only call this after the user chose Tailscale.
pub fn certificate(name: &str) -> Result<rustls::sign::CertifiedKey> {
    let pem = run(&["cert", "--cert-file", "-", "--key-file", "-", name])?;
    let certs = rustls_pemfile::certs(&mut &pem[..]).collect::<Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut &pem[..])?.ok_or_else(|| anyhow!("Tailscale returned no key"))?;
    Ok(rustls::sign::CertifiedKey::new(certs, rustls::crypto::aws_lc_rs::sign::any_supported_type(&key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reads_every_state() {
        let me = json!({"DNSName": "pc.example.ts.net.", "TailscaleIPs": ["fd7a::1", "100.101.2.3"]});
        assert_eq!(parse(&json!({"BackendState": "NeedsLogin"})), Status::SignedOut);
        assert_eq!(parse(&json!({"BackendState": "Stopped"})), Status::Stopped);
        assert_eq!(
            parse(&json!({"BackendState": "Running", "Self": me, "CertDomains": null})),
            Status::NoHttps { name: "pc.example.ts.net".into() }
        );
        assert_eq!(
            parse(&json!({"BackendState": "Running", "Self": me, "CertDomains": ["pc.example.ts.net"]})),
            Status::Ready { name: "pc.example.ts.net".into(), ip: "100.101.2.3".parse().unwrap() }
        );
    }
}
