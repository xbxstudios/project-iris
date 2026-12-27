//! Turns what is known about the connection into the one screen the user should see.
use crate::protocol::CameraStatus;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    FirstRun,
    Waiting,
    Approval,
    Connecting,
    Live,
    Weak,
    Reconnecting,
    Background,
    Stopped,
    Denied,
    CameraFailed,
    Error,
}

/// How long a lost phone keeps its place before the QR code comes back.
pub const LOST_SECS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Link {
    None,
    Open { camera: CameraStatus, picture: bool, had_picture: bool, weak: bool },
    Lost { camera: CameraStatus, secs: u64 },
}

#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub set_up: bool,
    pub server_failed: bool,
    pub approval: bool,
    pub show_code: bool,
    pub link: Link,
}

pub fn phase(f: &Facts) -> Phase {
    use CameraStatus as C;
    if f.server_failed {
        return Phase::Error;
    }
    if !f.set_up {
        return Phase::FirstRun;
    }
    if f.approval {
        return Phase::Approval;
    }
    if f.show_code {
        return Phase::Waiting;
    }
    match f.link {
        Link::None => Phase::Waiting,
        Link::Open { camera: C::Denied, .. } => Phase::Denied,
        Link::Open { camera: C::Failed, .. } => Phase::CameraFailed,
        Link::Open { camera: C::Stopped, .. } => Phase::Stopped,
        Link::Open { camera: C::Paused, .. } => Phase::Background,
        Link::Open { picture: true, weak, .. } => {
            if weak {
                Phase::Weak
            } else {
                Phase::Live
            }
        }
        Link::Open { had_picture: true, .. } => Phase::Reconnecting,
        Link::Open { .. } => Phase::Connecting,
        Link::Lost { secs, .. } if secs >= LOST_SECS => Phase::Waiting,
        // Safari drops the connection soon after it goes to the background.
        Link::Lost { camera: C::Paused, .. } => Phase::Background,
        Link::Lost { camera: C::Stopped, .. } => Phase::Stopped,
        Link::Lost { .. } => Phase::Reconnecting,
    }
}

/// Decides when to warn about a weak connection. Needs a few seconds of trouble, and a few good ones to recover,
/// so the warning does not flicker.
#[derive(Debug, Default, Clone)]
pub struct WeakMeter {
    run: u32,
    on: bool,
}

impl WeakMeter {
    /// Call once a second.
    pub fn update(&mut self, expected_fps: f64, fps: f64, loss_percent: f64) -> bool {
        let bad = fps < expected_fps * 0.6 || loss_percent > 8.0;
        self.run = if bad != self.on { self.run + 1 } else { 0 };
        if self.run >= 3 {
            (self.on, self.run) = (bad, 0)
        }
        self.on
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weak_warning_does_not_flicker() {
        let mut m = WeakMeter::default();
        let mut step = |fps, loss| m.update(30.0, fps, loss);
        assert!(!step(10.0, 0.0) && !step(10.0, 0.0) && !step(29.0, 0.0) && !step(10.0, 0.0) && !step(10.0, 0.0));
        assert!(step(29.0, 20.0));
        assert!(step(30.0, 0.0) && step(30.0, 0.0) && !step(30.0, 0.0));
    }
    const F: Facts = Facts { set_up: true, server_failed: false, approval: false, show_code: false, link: Link::None };
    fn open(camera: CameraStatus, picture: bool, had: bool, weak: bool) -> Phase {
        phase(&Facts { link: Link::Open { camera, picture, had_picture: had, weak }, ..F })
    }
    #[test]
    fn every_screen_is_reachable() {
        use CameraStatus::*;
        assert_eq!(phase(&Facts { set_up: false, ..F }), Phase::FirstRun);
        assert_eq!(phase(&Facts { server_failed: true, set_up: false, ..F }), Phase::Error);
        assert_eq!(phase(&F), Phase::Waiting);
        assert_eq!(phase(&Facts { approval: true, show_code: true, ..F }), Phase::Approval);
        assert_eq!(open(Starting, false, false, false), Phase::Connecting);
        assert_eq!(open(Live, true, true, false), Phase::Live);
        assert_eq!(open(Live, true, true, true), Phase::Weak);
        assert_eq!(open(Live, false, true, false), Phase::Reconnecting);
        assert_eq!(open(Paused, true, true, false), Phase::Background);
        assert_eq!(open(Denied, false, false, false), Phase::Denied);
        assert_eq!(open(Failed, false, false, false), Phase::CameraFailed);
        assert_eq!(open(Stopped, false, true, false), Phase::Stopped);
    }
    #[test]
    fn a_lost_phone_keeps_its_place_for_a_while() {
        let lost = |camera, secs| phase(&Facts { link: Link::Lost { camera, secs }, ..F });
        assert_eq!(lost(CameraStatus::Live, 5), Phase::Reconnecting);
        assert_eq!(lost(CameraStatus::Paused, 5), Phase::Background);
        assert_eq!(lost(CameraStatus::Live, LOST_SECS), Phase::Waiting);
    }
}
