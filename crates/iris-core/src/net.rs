//! Which addresses the phone server may use. Private networks and Tailscale only, never the public internet.
use std::net::{IpAddr, Ipv4Addr, UdpSocket};

pub fn is_lan(ip: Ipv4Addr) -> bool {
    ip.is_private()
}
/// Tailscale hands out addresses from 100.64.0.0/10.
pub fn is_tailscale(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 100 && (64..128).contains(&o[1])
}
/// The single gate every listener goes through.
pub fn may_listen(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v) if is_lan(v) || is_tailscale(v) || v.is_loopback())
}

/// This PC's address on the network that leads to the router. Asks the routing table and sends nothing.
pub fn lan_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(v) if is_lan(v) => Some(v),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_private_addresses_may_listen() {
        for ok in ["192.168.1.20", "10.0.0.5", "172.16.3.4", "172.31.255.1", "100.64.0.1", "100.101.2.3", "127.0.0.1"] {
            assert!(may_listen(ok.parse().unwrap()), "{ok}");
        }
        for no in
            ["0.0.0.0", "::", "::1", "8.8.8.8", "100.63.0.1", "100.128.0.1", "172.32.0.1", "169.254.1.1", "203.0.113.4"]
        {
            assert!(!may_listen(no.parse().unwrap()), "{no}");
        }
    }
}
