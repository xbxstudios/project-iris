//! What is remembered between two starts.
use crate::capture::Choice;
use iris_core::protocol::CameraRequest;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Via {
    Tailscale,
    Local,
}
impl Via {
    fn other(self) -> Self {
        match self {
            Via::Tailscale => Via::Local,
            Via::Local => Via::Tailscale,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Settings {
    pub(super) tailscale: bool,
    pub(super) local: bool,
    pub(super) certificate_done: bool,
    pub(super) prefer: Option<Via>,
    pub(super) want: CameraRequest,
    /** Look for updates only when asked. */
    pub(super) manual_updates: bool,
    /** Whether closing the window leaves the app running. Nothing until the user was asked. */
    pub(super) keep_running: Option<bool>,
    pub(super) folder: Option<PathBuf>,
    pub(super) capture: Choice,
    pub(super) feed: bool,
    /** Part of the feed's address. */
    pub(super) feed_key: Option<String>,
}

/// Tailscale, the home network, and which of them the code is for.
pub(super) type Ways = (bool, bool, Option<Via>);

impl Settings {
    pub(super) fn ways(&self) -> Ways {
        (self.tailscale, self.local, self.prefer)
    }
    pub(super) fn set_ways(&mut self, w: Ways) {
        (self.tailscale, self.local, self.prefer) = w;
    }
    pub(super) fn set_up(&self) -> bool {
        self.tailscale || self.local
    }
    /// Turns a way to connect on and shows its code from now on.
    pub(super) fn choose(&mut self, via: Via) {
        match via {
            Via::Tailscale => self.tailscale = true,
            Via::Local => self.local = true,
        }
        self.prefer = Some(via);
    }
    /// Back to the first question. What the phone already trusts stays true.
    pub(super) fn start_over(&mut self) {
        self.set_ways((false, false, None));
    }
    /// The phone can't open the home network's secure page before it trusts this PC.
    pub(super) fn needs_steps(&self) -> bool {
        self.local && self.prefer == Some(Via::Local) && !self.certificate_done
    }
    /// Turns a way to connect on or off. Refuses to turn the last one off, and tells whether it did what was asked.
    pub(super) fn connect(&mut self, via: Via, on: bool) -> bool {
        let (tailscale, local) = match via {
            Via::Tailscale => (on, self.local),
            Via::Local => (self.tailscale, on),
        };
        if !tailscale && !local {
            return false;
        }
        (self.tailscale, self.local) = (tailscale, local);
        if !on && self.prefer == Some(via) {
            self.prefer = Some(via.other());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn both() -> Settings {
        Settings { tailscale: true, local: true, ..Default::default() }
    }
    #[test]
    fn the_last_way_to_connect_stays_on() {
        let mut s = both();
        assert!(s.connect(Via::Local, false));
        assert!(!s.connect(Via::Tailscale, false));
        assert!(s.tailscale && !s.local && s.set_up());
        assert!(!Settings::default().set_up());
    }
    #[test]
    fn the_code_moves_to_the_way_that_is_left() {
        let mut s = Settings { prefer: Some(Via::Local), ..both() };
        s.connect(Via::Local, false);
        assert_eq!(s.prefer, Some(Via::Tailscale));
        // Turning it on again does not take the code back, only choosing it does.
        s.connect(Via::Local, true);
        assert_eq!(s.prefer, Some(Via::Tailscale));
        s.choose(Via::Local);
        assert_eq!(s.prefer, Some(Via::Local));
        // Without a choice there is nothing to move.
        let mut s = both();
        s.connect(Via::Local, false);
        assert_eq!(s.prefer, None);
    }
    #[test]
    fn the_certificate_steps_come_once_and_only_at_home() {
        let mut s = Settings::default();
        assert!(!s.needs_steps());
        s.choose(Via::Tailscale);
        assert!(!s.needs_steps());
        s.start_over();
        assert!(!s.set_up() && s.prefer.is_none());
        s.choose(Via::Local);
        assert!(s.needs_steps());
        s.certificate_done = true;
        s.start_over();
        s.choose(Via::Local);
        assert!(!s.needs_steps());
    }
    /// The names are in the files of installed copies, and an older file has fewer of them.
    #[test]
    fn saved_settings_stay_readable() {
        let s: Settings =
            serde_json::from_str(r#"{"local":true,"certificateDone":true,"prefer":"local","manualUpdates":true}"#)
                .unwrap();
        assert!(s.local && !s.tailscale && s.certificate_done && s.manual_updates && !s.feed);
        assert_eq!((s.prefer, s.folder, s.feed_key), (Some(Via::Local), None, None));
        assert_eq!(s.capture, Choice::default());
        let now = serde_json::to_value(Settings::default()).unwrap();
        let mut names: Vec<_> = now.as_object().unwrap().keys().map(String::as_str).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "capture",
                "certificateDone",
                "feed",
                "feedKey",
                "folder",
                "keepRunning",
                "local",
                "manualUpdates",
                "prefer",
                "tailscale",
                "want"
            ]
        );
    }
}
