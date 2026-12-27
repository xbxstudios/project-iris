//! When to look for a new version, and what happens once there is one.
use super::Control;
use crate::{capture::Recording, system, updater};
use std::time::Instant;

/// Looking by itself can be turned off. Then only the button looks.
fn due(by_itself: bool, at: Instant, now: Instant) -> bool {
    by_itself && now > at
}

impl Control {
    pub(super) fn check_updates(&mut self) {
        self.update_due = Instant::now() + updater::EVERY;
        if !self.update.may_check() {
            return;
        }
        self.update = updater::Status::Checking;
        updater::check(self.app.clone(), self.tx.clone());
    }
    pub(super) fn check_updates_when_due(&mut self) {
        if due(!self.set.manual_updates, self.update_due, Instant::now()) {
            self.check_updates();
        }
    }
    pub(super) fn update_ready(&mut self, r: Box<updater::Ready>) {
        self.update = updater::Status::Ready { version: r.version() };
        self.ready = Some(r);
    }
    pub(super) fn update_refused(&mut self, r: Box<updater::Ready>) {
        self.problem = Some(format!("{} did not start the update.", system::NAME));
        self.update_ready(r);
    }
    pub(super) fn install_update(&mut self) {
        if self.capture.recording != Recording::Off {
            self.problem = Some("Stop the recording first.".into());
            return;
        }
        if let Some(r) = self.ready.take() {
            // Installing ends this program at once.
            if std::mem::take(&mut self.dirty) {
                self.save();
            }
            self.update = updater::Status::Installing { version: r.version() };
            updater::install(r, self.tx.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_by_itself_only_when_allowed_and_due() {
        let at = Instant::now();
        let later = at + updater::EVERY;
        assert!(due(true, at, later) && !due(true, later, at) && !due(false, at, later));
    }
}
