//! Starting the setup again, and forgetting everything.
use super::{
    settings::{Settings, Ways},
    Control,
};
use crate::{
    capture::{Capture, Recording},
    system,
};
use iris_core::{
    certs::LocalCa,
    feed,
    protocol::{ByeReason, ServerMsg},
};

/// The setup was started again. Nothing is given up for it, so going back restores what was there.
pub(super) struct Again {
    pub(super) before: Ways,
    /// The first question is answered.
    pub(super) chosen: bool,
}

impl Control {
    /// Its screens have no button to stop a recording.
    fn records(&mut self) -> bool {
        let on = self.capture.recording != Recording::Off;
        if on {
            self.problem = Some("Stop the recording first.".into());
        }
        on
    }
    pub(super) fn set_up_again(&mut self) {
        if !self.set.set_up() || self.records() {
            return;
        }
        log::info!("the setup starts again");
        self.again = Some(Again { before: self.set.ways(), chosen: false });
        (self.show_code, self.steps_open, self.expecting) = (false, false, None);
        (self.problem, self.blocked) = (None, None);
        self.asked_tailscale = None;
        self.network();
    }
    /// A phone came through. One that comes back by itself does not answer the first question.
    pub(super) fn set_up_done(&mut self) {
        self.again.take_if(|a| a.chosen);
    }
    pub(super) fn set_up_left(&mut self) {
        if let Some(a) = self.again.take() {
            self.set.set_ways(a.before);
            (self.code, self.blocked) = (None, None);
            self.save();
            self.network();
        }
    }

    /// Like a first start. Recordings and snapshots belong to the user, and the webcam and the firewall rule to the
    /// system, which would ask for admin rights. The folder itself stays, so an older copy's folder isn't taken over.
    pub(super) fn reset(&mut self) {
        if self.records() {
            return;
        }
        log::info!("everything is reset");
        (self.problem, self.blocked) = (None, None);
        // Not left to the connection: a last message from the phone would bring its lens back.
        if let Some(c) = self.conn.take() {
            let _ = c.out.send(ServerMsg::Bye { reason: ByeReason::Revoked });
        }
        self.note(|a| a.revoke_all());
        (self.lost, self.last_device, self.expecting, self.again) = (None, None, None, None);
        (self.code, self.show_code, self.steps_open) = (None, false, false);
        self.engine.clear();

        // Nobody listens with the old certificate anymore.
        self.bound.clear();
        let _ = self.server.listen(&[], &[]);
        (self.issued_for, self.certificate, self.asked_tailscale) = (None, None, None);
        match LocalCa::renew(&self.store.path("certificates")) {
            Ok(ca) => {
                self.server.set_ca(ca.der.clone());
                self.ca = ca;
            }
            Err(e) => self.problem = Some(format!("The certificate could not be replaced. {e:#}")),
        }

        let key = feed::new_key();
        self.feed.renew(key.clone());
        self.set = Settings { feed_key: Some(key), ..Default::default() };
        self.server.set_want(self.set.want.clone());
        // A test run must not touch the real app's entry.
        if self.test.is_none() && self.starts_with_windows {
            if let Err(e) = system::start_at_sign_in(false) {
                self.problem = Some(format!("{} did not accept the change. {e:#}", system::NAME));
            }
            self.starts_with_windows = system::starts_at_sign_in();
        }
        (self.capture, self.newest, self.shell.asking) = (Capture::default(), None, false);
        self.watch_space();
        if let Err(e) = self.store.remove("interface.json") {
            self.problem = Some(format!("Settings could not be deleted: {e}"));
        }
        self.dirty = false;
        self.save();
        self.network();
    }
}
