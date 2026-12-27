//! Recordings and snapshots: starting, pausing with the phone, and stopping before the disk is full.
use super::{Control, Input};
use crate::{
    capture::{self, Choice, Recording, SnapshotKind},
    system,
};
use anyhow::{Context, Result};
use iris_core::{phase::Phase, APP_NAME};
use iris_media::record;
use std::path::PathBuf;

/// There is a recording that can still be paused or stopped.
fn running(r: Recording) -> bool {
    matches!(r, Recording::On | Recording::Paused)
}
fn may_start(r: Recording, closing: bool, phase: Phase) -> bool {
    r == Recording::Off && !closing && matches!(phase, Phase::Live | Phase::Weak)
}
/// Files have one of two frame rates, whichever is nearer to what arrives.
fn file_fps(arriving: Option<f64>) -> u32 {
    if arriving.is_some_and(|f| f > 45.0) {
        60
    } else {
        30
    }
}
/// What a running recording does: `picture` is whether the connected phone sends one, `lost` whether a phone may
/// still come back. `None` ends the recording.
fn with_phone(picture: Option<bool>, lost: bool) -> Option<Recording> {
    match picture {
        Some(true) => Some(Recording::On),
        None if !lost => None,
        _ => Some(Recording::Paused),
    }
}

impl Control {
    pub(super) fn folder(&self) -> PathBuf {
        capture::folder(&self.set.folder, &self.store.path(""))
    }
    /// Finishes files that a crash left behind.
    pub(super) fn rescue(&self) {
        let (tx, folder) = (self.tx.clone(), self.folder());
        std::thread::spawn(move || {
            let v = record::rescue(&folder, &format!("{APP_NAME} "));
            if !v.is_empty() {
                let _ = tx.send(Input::Rescued(v));
            }
        });
    }
    pub(super) fn captured(&mut self, p: PathBuf) {
        self.capture.saved = p.file_name().map(|n| n.to_string_lossy().into_owned());
        self.capture.count += 1;
        self.newest = Some(p);
    }
    fn fps(&self) -> u32 {
        file_fps(self.conn.as_ref().and_then(|c| c.stats.as_ref()).map(|s| s.fps))
    }
    /// Refused while a recording runs, because it keeps what it started with.
    pub(super) fn choose_capture(&mut self, choice: Choice) {
        if self.capture.recording == Recording::Off {
            self.set.capture = choice;
            self.save();
            self.watch_space();
        }
    }
    pub(super) fn start_recording(&mut self) {
        if !may_start(self.capture.recording, self.closing, self.phase()) {
            return;
        }
        self.problem = None;
        let (folder, plan, tx, engine) =
            (self.folder(), self.set.capture.plan(self.fps()), self.tx.clone(), self.engine.clone());
        (self.capture.recording, self.capture.seconds, self.starting) = (Recording::On, 0, true);
        std::thread::spawn(move || {
            let done = tx.clone();
            let _ = done.send(Input::Started((|| {
                std::fs::create_dir_all(&folder)?;
                if record::free(&folder).is_some_and(|f| f < 2 * capture::FULL) {
                    anyhow::bail!("The disk is full.")
                }
                engine.start_recording(&capture::free_name(&folder, &system::stamp(), "mp4"), plan, move |e| {
                    let _ = tx.send(Input::Record(e));
                })
            })()));
        });
    }
    pub(super) fn stop_recording(&mut self) {
        if !running(self.capture.recording) {
            return;
        }
        self.capture.recording = Recording::Saving;
        if !self.starting {
            self.engine.stop_recording();
        }
    }
    /// The encoder is open, or could not be.
    pub(super) fn recording_started(&mut self, r: Result<()>) {
        self.starting = false;
        match r {
            // Stopped again before it had begun.
            Ok(()) => {
                if self.capture.recording == Recording::Saving {
                    self.engine.stop_recording();
                }
            }
            Err(e) => {
                self.capture.recording = Recording::Off;
                self.problem = Some(format!("The recording could not start. {e:#}"));
                if self.closing {
                    self.publish(); // the log still gets the reason
                    return self.app.exit(0);
                }
            }
        }
    }
    pub(super) fn recording_done(&mut self, r: Result<PathBuf>) {
        (self.capture.recording, self.capture.seconds) = (Recording::Off, 0);
        match r {
            Ok(p) => self.captured(p),
            Err(e) => self.problem = Some(format!("The recording was not saved. {e:#}")),
        }
        if self.closing {
            self.publish(); // the log still gets the result
            return self.app.exit(0);
        }
    }
    pub(super) fn watch_space(&mut self) {
        let folder = self.folder();
        let (picture, plan) = (self.engine.size(), self.set.capture.plan(self.fps()));
        self.capture.choice = self.set.capture;
        self.capture.size = picture.map(|p| plan.size(p));
        self.capture.minute = picture.map(|p| capture::minute(p, plan));
        self.capture.room = picture.and_then(|p| capture::room(&folder, p, plan));
        self.capture.low = capture::low(self.capture.room);
        self.capture.folder = folder.to_string_lossy().into_owned();
        if running(self.capture.recording) && record::free(&folder).is_some_and(|f| f < capture::FULL) {
            self.stop_recording();
            self.problem = Some("The disk is full. The recording was stopped and saved.".into());
        }
    }
    /// A lost or paused phone pauses the recording. One that stays away ends it.
    pub(super) fn follow_phone(&mut self) {
        if !running(self.capture.recording) {
            return;
        }
        match with_phone(self.conn.as_ref().map(|c| c.picture), self.lost.is_some()) {
            Some(r) => self.capture.recording = r,
            None => self.stop_recording(),
        }
    }
    /// A recording is finished before the app goes away.
    pub(super) fn quit(&mut self) {
        if self.capture.recording == Recording::Off {
            if self.dirty {
                self.save();
            }
            return self.app.exit(0);
        }
        self.closing = true;
        self.stop_recording();
    }
    pub(super) fn snapshot(&mut self) {
        self.problem = None;
        let (engine, folder, tx, kind) =
            (self.engine.clone(), self.folder(), self.tx.clone(), self.set.capture.snapshots);
        std::thread::spawn(move || {
            let _ = tx.send(Input::Snapshot((|| {
                let (w, h, px) = engine.snapshot()?.context("There is no picture.")?;
                std::fs::create_dir_all(&folder)?;
                let (end, save): (_, fn(&_, _, _, &_) -> _) = match kind {
                    SnapshotKind::Png => ("png", record::save_png),
                    SnapshotKind::Jpeg => ("jpg", record::save_jpeg),
                };
                let p = capture::free_name(&folder, &system::stamp(), end);
                save(&p, w, h, &px)?;
                Ok(p)
            })()));
        });
    }
    pub(super) fn choose_folder(&mut self) {
        if !self.choosing {
            self.choosing = true;
            let (w, now, tx) = (self.window(), self.folder(), self.tx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(Input::Folder(system::pick_folder(w, &now)));
            });
        }
    }
    pub(super) fn folder_chosen(&mut self, r: Result<Option<PathBuf>>) {
        self.choosing = false;
        match r {
            Ok(Some(p)) => {
                self.set.folder = Some(p);
                self.newest = None;
                self.save();
            }
            Ok(None) => {}
            Err(e) => self.problem = Some(format!("The folder can’t be used. {e:#}")),
        }
    }
    pub(super) fn show_captures(&self) {
        match &self.newest {
            Some(p) if p.exists() => system::show_file(p),
            _ => {
                let d = self.folder();
                let _ = std::fs::create_dir_all(&d);
                system::open(&d.to_string_lossy());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Recording::*;
    #[test]
    fn records_only_a_picture_that_is_there() {
        assert!(may_start(Off, false, Phase::Live) && may_start(Off, false, Phase::Weak));
        for p in [Phase::Waiting, Phase::Connecting, Phase::Reconnecting, Phase::Background, Phase::Stopped] {
            assert!(!may_start(Off, false, p), "{p:?}");
        }
        for r in [On, Paused, Saving] {
            assert!(!may_start(r, false, Phase::Live), "{r:?}");
        }
        assert!(!may_start(Off, true, Phase::Live), "the app is closing");
    }
    #[test]
    fn only_a_running_recording_stops() {
        assert_eq!([Off, On, Paused, Saving].map(running), [false, true, true, false]);
    }
    #[test]
    fn the_recording_waits_for_the_phone_and_ends_without_it() {
        assert_eq!(with_phone(Some(true), false), Some(On));
        assert_eq!(with_phone(Some(false), false), Some(Paused));
        assert_eq!(with_phone(None, true), Some(Paused));
        assert_eq!(with_phone(None, false), None);
    }
    #[test]
    fn the_file_gets_the_nearer_frame_rate() {
        assert_eq!([None, Some(24.0), Some(45.0), Some(45.1), Some(60.0)].map(file_fps), [30, 30, 30, 60, 60]);
    }
}
