//! The webcam other apps see: installing, removing and keeping its name.
use super::{Control, Input};
use anyhow::Result;
use iris_core::APP_NAME;
use iris_media::webcam::{self, Installed};
use serde::Serialize;
use std::{
    sync::atomic::Ordering::SeqCst,
    time::{Duration, Instant},
};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WebcamStatus {
    Missing,
    Outdated,
    Working,
    Ready,
}
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Webcam {
    pub(super) status: WebcamStatus,
    pub(super) in_use: bool,
    pub(super) problem: Option<String>,
    /** As other apps list it. */
    pub(super) name: String,
    /** Comes from Iris' own driver. */
    pub(super) driver: bool,
}

pub(super) fn no_webcam() -> Webcam {
    Webcam { status: WebcamStatus::Missing, in_use: false, problem: None, name: APP_NAME.into(), driver: false }
}
impl From<Installed> for WebcamStatus {
    fn from(i: Installed) -> Self {
        match i {
            Installed::No => WebcamStatus::Missing,
            Installed::Outdated => WebcamStatus::Outdated,
            Installed::Yes => WebcamStatus::Ready,
        }
    }
}
/// What to show after a job. `now` is what is installed, and counts unless the job knows better.
fn after(job: Result<Option<WebcamStatus>>, now: WebcamStatus) -> (WebcamStatus, Option<String>) {
    match job {
        Ok(s) => (s.unwrap_or(now), None),
        Err(e) => (now, Some(format!("{e:#}"))),
    }
}
/// Whether the name should be looked at again, `secs` after the last time.
fn check_due(w: &Webcam, secs: u64) -> bool {
    // Names it could not restore are tried less often.
    let wait = if w.name == APP_NAME { 20 } else { 600 };
    w.status == WebcamStatus::Ready && !w.in_use && secs >= wait
}

impl Control {
    /// Looks for the webcam and from then on watches whether an app uses it.
    pub(super) fn start_webcam(&mut self) {
        self.webcam.status = WebcamStatus::Working;
        let named = self.tx.clone();
        self.webcam_job(move || {
            let r = webcam::installed().into();
            if r == WebcamStatus::Missing {
                return Ok(Some(r));
            }
            let _ = named.send(Input::WebcamName(webcam::ensure(APP_NAME)?));
            Ok(Some(r))
        });
        let (tx, engine) = (self.tx.clone(), self.engine.clone());
        std::thread::spawn(move || {
            let mut was = false;
            loop {
                let now = engine.webcam_beat();
                if now != was {
                    was = now;
                    if tx.send(Input::WebcamUse(now)).is_err() {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }
    /// `None` from the job means the user declined, so nothing changed.
    fn webcam_job(&self, f: impl FnOnce() -> Result<Option<WebcamStatus>> + Send + 'static) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Input::Webcam(f()));
        });
    }
    pub(super) fn webcam_done(&mut self, r: Result<Option<WebcamStatus>>) {
        self.webcam.driver = webcam::has_driver();
        (self.webcam.status, self.webcam.problem) = after(r, webcam::installed().into());
    }
    /// Without a choice, the webcam stays with the driver or with Windows, whichever it uses now.
    pub(super) fn set_up_webcam(&mut self, driver: Option<bool>) {
        if self.webcam.status == WebcamStatus::Working {
            return;
        }
        (self.webcam.status, self.webcam.problem) = (WebcamStatus::Working, None);
        let w = self.window();
        let named = self.tx.clone();
        self.webcam_job(move || {
            let driver = driver.unwrap_or_else(webcam::has_driver);
            let mut r = webcam::elevate(if driver { "--webcam-driver" } else { "--webcam-install" }, w);
            if driver {
                if let Some(why) = r.as_ref().err().and_then(|_| webcam::driver_problem(APP_NAME)) {
                    log::error!("webcam driver: {why}");
                }
                r = r.map_err(|e| e.context("The driver did not work here, so the Windows camera is in use."));
            }
            // Whatever happened, a camera that is still installed comes back.
            if webcam::installed() != Installed::No {
                let _ = named.send(Input::WebcamName(webcam::ensure(APP_NAME)?));
            }
            Ok(r?.then_some(WebcamStatus::Ready))
        });
    }
    pub(super) fn remove_webcam(&mut self) {
        if self.webcam.status == WebcamStatus::Working {
            return;
        }
        (self.webcam.status, self.webcam.problem) = (WebcamStatus::Working, None);
        let w = self.window();
        // Nothing is touched before Windows has the user's yes.
        self.webcam_job(move || match webcam::elevate("--webcam-remove", w) {
            Ok(true) => Ok(Some(WebcamStatus::Missing)),
            r => {
                if webcam::installed() != Installed::No {
                    webcam::ensure(APP_NAME)?;
                }
                r.map(|_| None)
            }
        });
    }
    /// Windows forgets the camera's plain name when its camera service restarts. Checked now and then, never while an app uses it.
    pub(super) fn keep_webcam(&mut self) {
        if !check_due(&self.webcam, self.webcam_checked.elapsed().as_secs()) || self.keeping.swap(true, SeqCst) {
            return;
        }
        self.webcam_checked = Instant::now();
        let (tx, busy) = (self.tx.clone(), self.keeping.clone());
        std::thread::spawn(move || {
            if let Ok(n) = webcam::ensure(APP_NAME) {
                let _ = tx.send(Input::WebcamName(n));
            }
            busy.store(false, SeqCst);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_job_that_changed_nothing_shows_what_is_installed() {
        use WebcamStatus::*;
        assert_eq!(after(Ok(Some(Ready)), Outdated), (Ready, None));
        // Declined.
        assert_eq!(after(Ok(None), Outdated), (Outdated, None));
        let e = anyhow::anyhow!("no rights").context("Not installed");
        assert_eq!(after(Err(e), Missing), (Missing, Some("Not installed: no rights".into())));
        assert_eq!(
            [Installed::No, Installed::Outdated, Installed::Yes].map(WebcamStatus::from),
            [Missing, Outdated, Ready]
        );
    }
    #[test]
    fn the_name_is_checked_now_and_then_but_never_in_use() {
        let ready = Webcam { status: WebcamStatus::Ready, ..no_webcam() };
        assert!(!check_due(&ready, 19) && check_due(&ready, 20));
        assert!(!check_due(&Webcam { in_use: true, ..ready.clone() }, 9999));
        assert!(!check_due(&Webcam { status: WebcamStatus::Outdated, ..ready.clone() }, 9999));
        let other = Webcam { name: format!("{APP_NAME} (Windows Virtual Camera)"), ..ready };
        assert!(!check_due(&other, 599) && check_due(&other, 600));
    }
}
