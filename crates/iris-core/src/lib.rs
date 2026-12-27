//! Everything about talking to a phone that does not touch video: protocol, pairing, certificates and the server.
pub mod certs;
pub mod feed;
pub mod net;
pub mod pairing;
pub mod phase;
pub mod protocol;
pub mod server;
pub mod tailscale;

/// Internal codename or final product name. Change it in tauri.conf.json, nowhere else.
pub const APP_NAME: &str = env!("APP_DISPLAY_NAME");

pub const HTTPS_PORT: u16 = 8443;
/// Serves only the local CA certificate and the page that explains it, and only with a setup token.
pub const CERT_PORT: u16 = 8480;
/// The OBS feed, on loopback only.
pub const FEED_PORT: u16 = 8481;

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn qr_svg(text: &str) -> String {
    qrcode::QrCode::new(text)
        .map(|q| q.render::<qrcode::render::svg::Color>().quiet_zone(false).min_dimensions(200, 200).build())
        .unwrap_or_default()
}
