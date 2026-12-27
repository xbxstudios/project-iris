//! Messages between a phone client and the PC, as JSON over one WebSocket (`/api/v1/session`).
//!
//! Nothing here assumes a browser. A native app pairs over the same endpoints, keeps the same cookie and
//! speaks the same messages. Unknown fields and unknown message types are ignored, so either side can add
//! to version 1 without breaking the other. Bump `VERSION` only when an existing message changes meaning.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClientMsg {
    /// Must be the first message.
    Hello {
        protocol: u32,
        client: ClientInfo,
    },
    /// WebRTC offer with all candidates included.
    Offer {
        sdp: String,
    },
    Camera(CameraReport),
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerMsg {
    Welcome {
        protocol: u32,
        app: String,
        want: CameraRequest,
    },
    Answer {
        sdp: String,
    },
    /// The PC asks for these settings. The phone applies what it can and reports the result.
    Want(CameraRequest),
    Error {
        code: ErrorCode,
        message: String,
    },
    Bye {
        reason: ByeReason,
    },
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    UnsupportedProtocol,
    BadMessage,
    MediaFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ByeReason {
    Revoked,
    Replaced,
    Closing,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ClientInfo {
    pub kind: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CameraStatus {
    #[default]
    Starting,
    Live,
    /// The system stopped the camera, for example because the page is in the background.
    Paused,
    /// The user pressed Stop on the phone.
    Stopped,
    Denied,
    Failed,
}

/// What the phone's camera can do and is doing right now. `None` means the phone does not offer it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(rename = "Camera")]
pub struct CameraReport {
    pub status: CameraStatus,
    pub detail: Option<String>,
    pub lenses: Vec<Lens>,
    pub lens: Option<String>,
    pub zoom_range: Option<Range>,
    pub zoom: Option<f64>,
    pub torch_available: bool,
    pub torch: bool,
    pub white_balance_lock: bool,
    pub white_balance_locked: bool,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// The change was made on the phone, so the PC takes over lens, zoom and torch from this report.
    pub chosen_here: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Lens {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub front: bool,
    #[serde(default)]
    pub kind: LensKind,
    /// Magnification compared to the main camera, for example 0.5 for an ultra wide lens. `None` when the phone can't tell.
    #[serde(default)]
    pub factor: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LensKind {
    /// Several lenses acting as one. The phone switches between them while zooming.
    Auto,
    UltraWide,
    Wide,
    Telephoto,
    Front,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    #[serde(default)]
    pub step: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Call,
    Studio,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CameraRequest {
    pub mode: Mode,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub lens: Option<String>,
    pub zoom: Option<f64>,
    pub torch: bool,
    pub white_balance_locked: bool,
    /// Starting guess for the video bitrate. Browsers otherwise begin near 0.3 Mbit/s and take many seconds to climb.
    pub start_kbps: u32,
    pub max_kbps: u32,
}

impl Default for CameraRequest {
    fn default() -> Self {
        Self::for_mode(Mode::Call)
    }
}

impl CameraRequest {
    pub fn for_mode(mode: Mode) -> Self {
        let (width, height, start_kbps, max_kbps) = match mode {
            Mode::Call => (1920, 1080, 6_000, 12_000),
            Mode::Studio => (3840, 2160, 10_000, 35_000),
            Mode::Remote => (1280, 720, 1_500, 5_000),
        };
        Self {
            mode,
            width,
            height,
            fps: 30,
            lens: None,
            zoom: None,
            torch: false,
            white_balance_locked: false,
            start_kbps,
            max_kbps,
        }
    }

    /// Switches mode and keeps what the user chose about the camera itself.
    pub fn set_mode(&mut self, mode: Mode) {
        let Self { lens, zoom, torch, white_balance_locked, .. } = self.clone();
        *self = Self { lens, zoom, torch, white_balance_locked, ..Self::for_mode(mode) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_stable() {
        let hello: ClientMsg =
            serde_json::from_str(r#"{"t":"hello","protocol":1,"client":{"kind":"web","version":"1","later":true}}"#)
                .unwrap();
        assert!(matches!(hello, ClientMsg::Hello { protocol: 1, .. }));
        let cam: ClientMsg = serde_json::from_str(r#"{"t":"camera","status":"live","zoomRange":{"min":0.5,"max":10},"whiteBalanceLock":true,"lenses":[{"id":"a","label":"Ultra wide","kind":"ultraWide","factor":0.5},{"id":"b","label":"Old"},{"id":"c","label":"New","kind":"periscope"}]}"#).unwrap();
        let ClientMsg::Camera(c) = cam else { panic!() };
        assert_eq!((c.status, c.zoom_range.unwrap().max, c.white_balance_lock), (CameraStatus::Live, 10.0, true));
        assert_eq!(
            c.lenses.iter().map(|l| (l.kind, l.factor)).collect::<Vec<_>>(),
            [(LensKind::UltraWide, Some(0.5)), (LensKind::Other, None), (LensKind::Other, None)]
        );
        let v = serde_json::to_value(ServerMsg::Want(CameraRequest::default())).unwrap();
        assert_eq!(
            (v["t"].as_str(), v["startKbps"].as_u64(), v["mode"].as_str()),
            (Some("want"), Some(6000), Some("call"))
        );
        assert_eq!(serde_json::to_value(ServerMsg::Bye { reason: ByeReason::Revoked }).unwrap()["reason"], "revoked");
    }

    #[test]
    fn unknown_messages_do_not_break_older_peers() {
        assert_eq!(serde_json::from_str::<ClientMsg>(r#"{"t":"fromTheFuture","x":1}"#).unwrap(), ClientMsg::Unknown);
        assert_eq!(serde_json::from_str::<ServerMsg>(r#"{"t":"fromTheFuture"}"#).unwrap(), ServerMsg::Unknown);
        assert!(serde_json::from_str::<ClientMsg>("not json").is_err());
    }

    #[test]
    fn changing_mode_keeps_camera_choices() {
        let mut r = CameraRequest { lens: Some("tele".into()), torch: true, ..Default::default() };
        r.set_mode(Mode::Studio);
        assert_eq!((r.height, r.lens.as_deref(), r.torch), (2160, Some("tele"), true));
    }
}
