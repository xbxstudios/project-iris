//! Everything the interface shows, in one description.
use super::{
    settings::Via,
    webcam::{no_webcam, Webcam},
};
use crate::{capture::Capture, updater};
use iris_core::{pairing::*, phase::Phase, protocol::*, tailscale, APP_NAME};
use iris_media::Stats;
use serde::Serialize;
use std::net::Ipv4Addr;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub(super) url: String,
    pub(super) qr: String,
    pub(super) via: Via,
    pub(super) expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Steps {
    /// One code for the certificate and for pairing. The phone's page explains the way.
    pub(super) url: String,
    pub(super) qr: String,
    /// Only the certificate, for doing it by hand.
    pub(super) by_hand: String,
    pub(super) name: String,
    /// A phone opened one of them.
    pub(super) opened: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "State")]
pub struct UiState {
    pub(super) app: String,
    /// Some steps and words differ there.
    pub(super) linux: bool,
    pub(super) phase: Phase,
    pub(super) problem: Option<String>,
    /// The setup was started again from the settings, and the user can still go back.
    pub(super) again: bool,
    pub(super) code: Option<Code>,
    pub(super) steps: Option<Steps>,
    pub(super) approval: Option<Approval>,
    pub(super) devices: Vec<Device>,
    pub(super) connected: Option<String>,
    pub(super) camera: Option<CameraReport>,
    pub(super) want: CameraRequest,
    pub(super) stats: Option<Stats>,
    pub(super) picture: Option<(u32, u32)>,
    pub(super) use_tailscale: bool,
    pub(super) use_local: bool,
    pub(super) prefer: Option<Via>,
    pub(super) tailscale: Option<tailscale::Status>,
    pub(super) lan: Option<Ipv4Addr>,
    pub(super) can_close_code: bool,
    pub(super) webcam: Webcam,
    pub(super) firewall_blocks: bool,
    pub(super) starts_with_windows: bool,
    /// The desktop shows the tray icon. Without it, closing the window quits.
    pub(super) tray: bool,
    /// Closing the window leaves the app in the tray.
    pub(super) keeps_running: bool,
    /// The window was closed for the first time, and the user should say what that means.
    pub(super) ask_close: bool,
    /// The packaged version, which is also what the updater compares.
    pub(super) version: String,
    pub(super) update: updater::Status,
    pub(super) updates_itself: bool,
    pub(super) capture: Capture,
    /// Where OBS finds the feed, while it is on.
    pub(super) feed: Option<String>,
    pub(super) feed_watched: bool,
}
impl Default for UiState {
    fn default() -> Self {
        Self {
            app: APP_NAME.into(),
            linux: cfg!(target_os = "linux"),
            phase: Phase::Connecting,
            problem: None,
            again: false,
            code: None,
            steps: None,
            approval: None,
            devices: vec![],
            connected: None,
            camera: None,
            want: Default::default(),
            stats: None,
            picture: None,
            use_tailscale: false,
            use_local: false,
            prefer: None,
            tailscale: None,
            lan: None,
            can_close_code: false,
            webcam: no_webcam(),
            firewall_blocks: false,
            starts_with_windows: false,
            tray: false,
            keeps_running: true,
            ask_close: false,
            version: String::new(),
            update: updater::Status::start(),
            updates_itself: true,
            capture: Capture::default(),
            feed: None,
            feed_watched: false,
        }
    }
}
