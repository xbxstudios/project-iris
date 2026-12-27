//! The connected phone: its messages, its video and what its camera is asked for.
use super::{Control, Input};
use iris_core::{
    pairing::{Device, SETUP_SECS},
    phase::*,
    protocol::*,
    server::Event,
    unix_now,
};
use iris_media::{receive, Session, SessionEvent, Stats};
use std::{net::IpAddr, time::Instant};
use tokio::sync::mpsc::UnboundedSender;

pub(super) struct Conn {
    pub(super) id: u64,
    pub(super) device: Device,
    pub(super) out: UnboundedSender<ServerMsg>,
    pub(super) report: CameraReport,
    pub(super) session: Option<Session>,
    pub(super) run: u64,
    pub(super) stats: Option<Stats>,
    pub(super) picture: bool,
    pub(super) had: bool,
    pub(super) weak: bool,
    pub(super) meter: WeakMeter,
}
pub(super) struct Lost {
    pub(super) device: Device,
    pub(super) report: CameraReport,
    pub(super) at: Instant,
}

/// Applies a change from the interface. What is `None` stays.
pub(super) fn change(
    w: &mut CameraRequest,
    lens: Option<String>,
    zoom: Option<f64>,
    torch: Option<bool>,
    white_balance_locked: Option<bool>,
) {
    // Zoom belongs to a lens, so a new lens starts at its own default.
    if lens.is_some() && lens != w.lens {
        (w.lens, w.zoom, w.torch) = (lens, None, false);
    }
    if zoom.is_some() {
        w.zoom = zoom
    }
    w.torch = torch.unwrap_or(w.torch);
    w.white_balance_locked = white_balance_locked.unwrap_or(w.white_balance_locked);
}
/// A scene can ask for more zoom than this phone's lens has. The phone goes as far as it can, so the PC shows that.
/// Tells whether anything changed.
fn limit(w: &mut CameraRequest, r: &CameraReport) -> bool {
    let (Some(zoom), Some(range)) = (w.zoom, r.zoom_range) else { return false };
    // The range belongs to the lens in the report, which can still be the one before.
    if r.status != CameraStatus::Live || r.lens != w.lens {
        return false;
    }
    let fits = zoom.min(range.max).max(range.min);
    w.zoom = Some(fits);
    fits != zoom
}
/// The phone has its own lens, zoom and torch controls, so the PC follows them. Tells whether anything was taken over.
fn follow(w: &mut CameraRequest, r: &CameraReport) -> bool {
    let news = r.status == CameraStatus::Live && r.lens.is_some() && (r.chosen_here || r.lens != w.lens);
    if news {
        (w.lens, w.zoom, w.torch) = (r.lens.clone(), r.zoom, r.torch);
    }
    news
}
/// A camera that runs slower than asked is not a weak connection.
fn expected_fps(camera: f64, want: u32) -> f64 {
    if camera > 0.0 {
        camera.min(want as f64)
    } else {
        want as f64
    }
}
/// `lost` and `expecting` come with the seconds since then.
fn link(open: Option<Link>, lost: Option<(CameraStatus, u64)>, expecting: Option<u64>) -> Link {
    match (open, lost) {
        (Some(l), _) => l,
        (None, Some((camera, secs))) => Link::Lost { camera, secs },
        // Long enough to find and press the button on the phone.
        _ if expecting.is_some_and(|secs| secs < LOST_SECS) => {
            Link::Open { camera: CameraStatus::Starting, picture: false, had_picture: false, weak: false }
        }
        _ => Link::None,
    }
}

impl Control {
    fn send(&self, m: ServerMsg) {
        if let Some(c) = &self.conn {
            let _ = c.out.send(m);
        }
    }
    pub(super) fn want_changed(&mut self) {
        self.server.set_want(self.set.want.clone());
        self.send(ServerMsg::Want(self.set.want.clone()));
        self.dirty = true;
    }
    pub(super) fn phone(&mut self, e: Event) {
        match e {
            Event::SetupOpened => {
                if let Some(s) = self.steps.as_mut().filter(|s| !s.opened) {
                    s.opened = true;
                    self.access.extend_token(unix_now());
                    self.steps_until = unix_now() + SETUP_SECS;
                }
            }
            // The number is read from `access`, and a code that is used up is replaced once it comes to nothing.
            Event::PairRequested(_) => {}
            Event::PairDone(_) => {
                self.show_code = false;
                self.set_up_done();
            }
            Event::Connected { conn, device, out } => {
                if let Some(old) = self.conn.take() {
                    let _ = old.out.send(ServerMsg::Bye { reason: ByeReason::Replaced });
                }
                let back = self.last_device.as_ref() == Some(&device.id);
                if !back {
                    self.stop_recording();
                    self.engine.clear();
                }
                (self.last_device, self.show_code, self.steps_open, self.expecting) =
                    (Some(device.id.clone()), false, false, None);
                self.set_up_done();
                let had = back && self.lost.is_some();
                self.lost = None;
                self.conn = Some(Conn {
                    id: conn,
                    device,
                    out,
                    report: Default::default(),
                    session: None,
                    run: 0,
                    stats: None,
                    picture: false,
                    had,
                    weak: false,
                    meter: Default::default(),
                });
            }
            Event::Message { conn, msg } => {
                let Some(c) = self.conn.as_mut().filter(|c| c.id == conn) else { return };
                match msg {
                    ClientMsg::Offer { sdp } => {
                        self.runs += 1;
                        let (run, tx) = (self.runs, self.tx.clone());
                        (c.session, c.run) = (None, run);
                        let ips: Vec<_> = self
                            .bound
                            .iter()
                            .filter_map(|a| match a.ip() {
                                IpAddr::V4(v) => Some(v),
                                _ => None,
                            })
                            .collect();
                        match receive(
                            &sdp,
                            &ips,
                            self.engine.clone(),
                            Box::new(move |event| {
                                let _ = tx.send(Input::Media { run, event });
                            }),
                        ) {
                            Ok((sdp, s)) => {
                                c.session = Some(s);
                                let _ = c.out.send(ServerMsg::Answer { sdp });
                            }
                            Err(e) => {
                                self.problem = Some(format!("The video could not start. {e:#}"));
                                let _ = c.out.send(ServerMsg::Error {
                                    code: ErrorCode::MediaFailed,
                                    message: "The PC could not start the video.".into(),
                                });
                            }
                        }
                    }
                    ClientMsg::Camera(r) => {
                        // Both have to run, so no `||` between the calls.
                        let (followed, limited) = (follow(&mut self.set.want, &r), limit(&mut self.set.want, &r));
                        if followed || limited {
                            self.server.set_want(self.set.want.clone());
                            self.dirty = true;
                        }
                        c.report = r;
                    }
                    ClientMsg::Hello { .. } | ClientMsg::Unknown => {}
                }
            }
            Event::Gone { conn } => {
                if self.conn.as_ref().is_some_and(|c| c.id == conn) {
                    let c = self.conn.take().unwrap();
                    // A revoked phone does not keep a place.
                    if self.access.devices().iter().any(|d| d.id == c.device.id) {
                        self.lost = Some(Lost { device: c.device, report: c.report, at: Instant::now() });
                    } else {
                        self.engine.clear();
                        self.last_device = None;
                    }
                }
            }
        }
    }
    pub(super) fn media(&mut self, run: u64, e: SessionEvent) {
        let Some(c) = self.conn.as_mut().filter(|c| c.run == run) else { return };
        match e {
            SessionEvent::Picture => {
                (c.picture, c.had) = (true, true);
                self.problem = None;
                let _ = self.engine.show(self.shell.open);
            }
            SessionEvent::Stats(s) => {
                c.picture = c.had && s.fps > 0.0;
                let expected = expected_fps(c.report.fps, self.set.want.fps);
                c.weak = c.picture && c.meter.update(expected, s.fps, s.loss_percent);
                c.stats = Some(s);
            }
            SessionEvent::Problem(p) => self.problem = Some(format!("The video stopped. {p}")),
            SessionEvent::Ended => {
                (c.session, c.picture, c.stats) = (None, false, None);
                let _ = c.out.send(ServerMsg::Error {
                    code: ErrorCode::MediaFailed,
                    message: "The video connection ended.".into(),
                });
            }
        }
    }
    pub(super) fn link(&self) -> Link {
        link(
            self.conn.as_ref().map(|c| Link::Open {
                camera: c.report.status,
                picture: c.picture,
                had_picture: c.had,
                weak: c.weak,
            }),
            self.lost.as_ref().map(|l| (l.report.status, l.at.elapsed().as_secs())),
            self.expecting.map(|t| t.elapsed().as_secs()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn want() -> CameraRequest {
        CameraRequest { lens: Some("wide".into()), zoom: Some(2.0), torch: true, ..Default::default() }
    }
    #[test]
    fn a_new_lens_starts_at_its_own_zoom() {
        let mut w = want();
        change(&mut w, Some("tele".into()), None, None, None);
        assert_eq!((w.lens.as_deref(), w.zoom, w.torch), (Some("tele"), None, false));
        // A zoom that comes along with it counts.
        change(&mut w, Some("front".into()), Some(1.5), Some(true), None);
        assert_eq!((w.lens.as_deref(), w.zoom, w.torch), (Some("front"), Some(1.5), true));
    }
    #[test]
    fn the_same_lens_keeps_everything_else() {
        let mut w = want();
        change(&mut w, Some("wide".into()), None, None, None);
        assert_eq!(w, want());
        change(&mut w, None, Some(3.0), None, Some(true));
        assert_eq!(w, CameraRequest { zoom: Some(3.0), white_balance_locked: true, ..want() });
    }
    #[test]
    fn the_pc_follows_the_phone_only_when_it_chose_something() {
        let report = CameraReport {
            status: CameraStatus::Live,
            lens: Some("wide".into()),
            zoom: Some(5.0),
            ..Default::default()
        };
        // An ordinary report while a slider moves must not pull the zoom back.
        let mut w = want();
        assert!(!follow(&mut w, &report));
        assert_eq!(w, want());
        assert!(follow(&mut w, &CameraReport { chosen_here: true, ..report.clone() }));
        assert_eq!((w.zoom, w.torch), (Some(5.0), false));
        assert!(follow(&mut w, &CameraReport { lens: Some("tele".into()), ..report.clone() }));
        assert_eq!(w.lens.as_deref(), Some("tele"));
        for r in [
            CameraReport { status: CameraStatus::Paused, chosen_here: true, ..report.clone() },
            CameraReport { lens: None, chosen_here: true, ..report },
        ] {
            assert!(!follow(&mut w, &r), "{r:?}");
        }
    }
    #[test]
    fn a_zoom_the_lens_does_not_have_ends_at_its_limit() {
        let report = CameraReport {
            status: CameraStatus::Live,
            lens: Some("wide".into()),
            zoom_range: Some(Range { min: 1.0, max: 1.5, step: 0.1 }),
            ..Default::default()
        };
        let mut w = want();
        assert!(limit(&mut w, &report));
        assert_eq!(w, CameraRequest { zoom: Some(1.5), ..want() });
        assert!(!limit(&mut w, &report));
        // The range of another lens, of a camera that isn't running, or none at all says nothing.
        for r in [
            CameraReport { lens: Some("tele".into()), ..report.clone() },
            CameraReport { status: CameraStatus::Paused, ..report.clone() },
            CameraReport { zoom_range: None, ..report },
        ] {
            let mut w = want();
            assert!(!limit(&mut w, &r), "{r:?}");
            assert_eq!(w, want());
        }
    }
    #[test]
    fn a_slow_camera_is_not_a_weak_connection() {
        assert_eq!([expected_fps(24.0, 30), expected_fps(60.0, 30), expected_fps(0.0, 30)], [24.0, 30.0, 30.0]);
    }
    #[test]
    fn an_approved_phone_has_time_to_start_its_camera() {
        let starting = Link::Open { camera: CameraStatus::Starting, picture: false, had_picture: false, weak: false };
        assert_eq!(link(None, None, Some(LOST_SECS - 1)), starting);
        assert_eq!(link(None, None, Some(LOST_SECS)), Link::None);
        assert_eq!(link(None, None, None), Link::None);
        // A phone that is here, or was here, says more.
        let live = Link::Open { camera: CameraStatus::Live, picture: true, had_picture: true, weak: false };
        assert_eq!(link(Some(live), Some((CameraStatus::Live, 3)), Some(0)), live);
        let lost = Link::Lost { camera: CameraStatus::Paused, secs: 3 };
        assert_eq!(link(None, Some((CameraStatus::Paused, 3)), Some(0)), lost);
    }
}
