//! The window comes and goes, the webcam stays. Without a tray icon nobody could find a hidden app, so then the
//! window stays open and closing it quits.
use super::{Control, Input};
use crate::{capture::Recording, system, tray::Tray};
use iris_core::phase::Phase;
use std::time::{Duration, Instant};
use tauri::Manager;

/// How long a quiet start waits for the tray. When signing in, the desktop may need longer than Iris.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(super) struct Shell {
    /// The page has drawn. Before that the window would flash empty.
    drawn: bool,
    /// The user sees the window, or will as soon as it has drawn.
    pub(super) open: bool,
    icon: Option<Tray>,
    /// The desktop really shows the icon.
    pub(super) tray: bool,
    quiet_until: Option<Instant>,
    /// Shown once, the first time the window is closed.
    pub(super) asking: bool,
}

#[derive(Debug, PartialEq)]
enum Closing {
    Quit,
    Hide,
    Ask,
}
/// What closing the window means. `keep` is the user's choice, if there was one.
fn on_close(tray: bool, paired: bool, keep: Option<bool>, asking: bool) -> Closing {
    match keep {
        // Nobody would find it again, or there is no phone that could connect.
        _ if !tray || !paired => Closing::Quit,
        Some(false) => Closing::Quit,
        None if !asking => Closing::Ask,
        _ => Closing::Hide,
    }
}
/// A window that nobody can bring back has to come by itself.
fn lost(open: bool, tray: bool, quiet_until: Option<Instant>, now: Instant) -> bool {
    !open && !tray && quiet_until.is_none_or(|t| now >= t)
}
fn status(phase: Phase, recording: Recording, phone: &str) -> String {
    match recording {
        Recording::On => return "Recording".into(),
        Recording::Paused => return "Recording paused".into(),
        Recording::Saving => return "Saving the recording…".into(),
        Recording::Off => {}
    }
    match phase {
        Phase::Live => return format!("{phone} connected"),
        Phase::Weak => "Weak connection",
        Phase::Reconnecting => "Reconnecting",
        Phase::Background => "Camera paused",
        Phase::Stopped => "Camera stopped",
        Phase::Denied => "No camera access",
        Phase::CameraFailed => "Camera problem",
        Phase::FirstRun => "Not set up",
        Phase::Waiting => "No phone connected",
        Phase::Approval => "New phone",
        Phase::Connecting => "Connecting",
        Phase::Error => "Not running",
    }
    .into()
}

impl Control {
    /// Only for the interface thread. `quiet` leaves the window closed, unless there is still something to set up.
    pub(super) fn start_window(&mut self, quiet: bool) {
        // Test runs have no icon unless told otherwise, so closing their window ends them.
        if self.test.is_none() || std::env::var_os("IRIS_TRAY").is_some() {
            match Tray::new(&self.app, self.tx.clone()) {
                Ok(t) => {
                    self.shell.icon = Some(t);
                    let tx = self.tx.clone();
                    system::watch_tray(move |shown| tx.send(Input::Tray(shown)).is_ok());
                }
                Err(e) => log::error!("no tray icon: {e}"),
            }
        }
        let quiet = quiet && !self.access.devices().is_empty();
        self.shell.open = !quiet;
        self.shell.quiet_until = quiet.then(|| Instant::now() + PATIENCE);
    }
    pub(super) fn drawn(&mut self) {
        self.shell.drawn = true;
        if self.shell.open {
            if let Some(w) = self.app.get_webview_window("main") {
                let _ = w.show();
            }
        }
    }
    pub(super) fn open_window(&mut self) {
        if !self.shell.open {
            log::info!("window opens");
        }
        self.shell.open = true;
        self.shell.quiet_until = None;
        let _ = self.engine.show(self.engine.size().is_some());
        if !self.shell.drawn {
            return;
        }
        if let Some(w) = self.app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
    fn hide_window(&mut self) {
        log::info!("window hides, still running");
        (self.shell.open, self.shell.asking) = (false, false);
        if let Some(w) = self.app.get_webview_window("main") {
            let _ = w.hide();
        }
        // The webcam, recordings and the feed go on. Only the preview has nobody to see it.
        let _ = self.engine.show(false);
    }
    pub(super) fn close_window(&mut self) {
        let paired = !self.access.devices().is_empty();
        match on_close(self.shell.tray, paired, self.set.keep_running, self.shell.asking) {
            Closing::Quit => self.quit(),
            Closing::Hide => self.hide_window(),
            Closing::Ask => self.shell.asking = true,
        }
    }
    /// The answer to the question, or nothing when the user goes back.
    pub(super) fn close_answered(&mut self, keep: Option<bool>) {
        self.shell.asking = false;
        if keep.is_some() {
            self.set.keep_running = keep;
            self.save();
            self.close_window();
        }
    }
    pub(super) fn watch_window(&mut self) {
        if lost(self.shell.open, self.shell.tray, self.shell.quiet_until, Instant::now()) {
            self.open_window();
        }
    }
    pub(super) fn tell_tray(&mut self) {
        let phase = self.phase();
        // Only the window can answer it.
        if phase == Phase::Approval && !self.shell.open {
            self.open_window();
        }
        let text = status(phase, self.capture.recording, self.conn.as_ref().map_or("Phone", |c| &c.device.name));
        if let Some(t) = &mut self.shell.icon {
            t.say(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_never_hides_an_app_that_nobody_can_find() {
        for keep in [None, Some(true), Some(false)] {
            for asking in [false, true] {
                assert_eq!(on_close(false, true, keep, asking), Closing::Quit);
                assert_eq!(on_close(true, false, keep, asking), Closing::Quit, "no phone yet");
            }
        }
    }
    #[test]
    fn closing_asks_once_and_then_does_what_was_chosen() {
        assert_eq!(on_close(true, true, None, false), Closing::Ask);
        // Closing again instead of answering.
        assert_eq!(on_close(true, true, None, true), Closing::Hide);
        assert_eq!(on_close(true, true, Some(true), false), Closing::Hide);
        assert_eq!(on_close(true, true, Some(false), false), Closing::Quit);
    }
    #[test]
    fn a_hidden_window_returns_when_the_tray_is_gone() {
        let now = Instant::now();
        let later = Some(now + PATIENCE);
        assert!(lost(false, false, None, now));
        assert!(!lost(false, true, None, now) && !lost(true, false, None, now));
        // A quiet start gives the desktop time to show its tray.
        assert!(!lost(false, false, later, now) && lost(false, false, later, now + PATIENCE));
    }
    #[test]
    fn the_tray_names_the_recording_first() {
        assert_eq!(status(Phase::Live, Recording::On, "iPhone"), "Recording");
        assert_eq!(status(Phase::Live, Recording::Off, "iPhone"), "iPhone connected");
        assert_eq!(status(Phase::Waiting, Recording::Saving, "Phone"), "Saving the recording…");
    }
}
