//! Owns everything that changes over time. All inputs arrive in one queue, so there is no shared state to lock,
//! and the interface gets one complete description of what to show.
use crate::{
    capture::{self, Capture, Recording},
    store::Store,
    system, updater,
};
use anyhow::{Context, Result};
use iris_core::{
    certs::*,
    feed::{self, Feed, FeedEvent},
    net,
    pairing::*,
    phase::*,
    protocol::*,
    qr_svg,
    server::*,
    tailscale, unix_now, APP_NAME, CERT_PORT, FEED_PORT, HTTPS_PORT,
};
use iris_media::{
    receive,
    record::{self, RecordEvent},
    webcam, Engine, Session, SessionEvent, Stats,
};
use serde::{Deserialize, Serialize};
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Via {
    Tailscale,
    Local,
}

/// What the interface can ask for.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    /// First run, or adding the other way to connect later.
    Use {
        via: Via,
    },
    /// Show the QR code even while a phone is remembered or connected.
    ShowCode {
        via: Option<Via>,
    },
    HideCode,
    /// The iPhone trusts the local certificate now, or the user wants to see the steps again.
    CertificateSteps {
        open: bool,
    },
    Decide {
        id: String,
        allow: bool,
    },
    Rename {
        id: String,
        name: String,
    },
    Revoke {
        id: String,
    },
    Mode {
        mode: Mode,
    },
    Size {
        width: u32,
        height: u32,
        fps: u32,
    },
    Camera {
        lens: Option<String>,
        zoom: Option<f64>,
        torch: Option<bool>,
        white_balance_locked: Option<bool>,
    },
    /// Installs or updates the webcam. Windows asks for admin rights.
    WebcamSetUp,
    WebcamRemove,
    /// Replaces the blocking firewall rules. Windows asks for admin rights.
    FirewallAllow,
    /// Turns one way to connect on or off. The last one stays on.
    Connection {
        via: Via,
        on: bool,
    },
    StartWithWindows {
        on: bool,
    },
    /// The page for a Browser Source in OBS.
    Feed {
        on: bool,
    },
    Open {
        what: Place,
    },
    UpdateCheck,
    /// Restarts the app into the downloaded version.
    UpdateInstall,
    UpdateByItself {
        on: bool,
    },
    /// Starts or stops.
    Record {
        on: bool,
    },
    Snapshot,
    /// Opens Windows' folder window.
    ChooseFolder,
    /// Opens the folder, at the newest file if there is one.
    ShowCaptures,
    Retry,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Source,
    Releases,
    Data,
}
const SOURCE: &str = "https://github.com/xbxstudios/project-iris";

pub enum Input {
    Ui(Command),
    Server(Event),
    Media {
        run: u64,
        event: SessionEvent,
    },
    Tailscale(tailscale::Status),
    Certificate(String, Result<rustls::sign::CertifiedKey>),
    Webcam(Result<Option<WebcamStatus>>),
    WebcamUse(bool),
    Feed(FeedEvent),
    WebcamName(String),
    Firewall(Result<bool>),
    /** The picture may have a new shape. */
    Look,
    Update(updater::Status),
    UpdateReady(Box<updater::Ready>),
    UpdateRefused(Box<updater::Ready>),
    /** The encoder is open, or could not be. */
    Started(Result<()>),
    Record(RecordEvent),
    Rescued(Vec<PathBuf>),
    Snapshot(Result<PathBuf>),
    Folder(Result<Option<PathBuf>>),
    /** The window was asked to close. */
    Close,
    Tick,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    tailscale: bool,
    local: bool,
    certificate_done: bool,
    prefer: Option<Via>,
    want: CameraRequest,
    /** Look for updates only when asked. */
    manual_updates: bool,
    folder: Option<PathBuf>,
    feed: bool,
    /** Part of the feed's address. */
    feed_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    url: String,
    qr: String,
    via: Via,
    expires: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Steps {
    url: String,
    qr: String,
    name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WebcamStatus {
    Missing,
    Outdated,
    Working,
    Ready,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Webcam {
    status: WebcamStatus,
    in_use: bool,
    problem: Option<String>,
    /** As other apps list it. */
    name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    app: String,
    /// Some steps and words differ there.
    linux: bool,
    phase: Phase,
    problem: Option<String>,
    code: Option<Code>,
    steps: Option<Steps>,
    approval: Option<Approval>,
    devices: Vec<Device>,
    connected: Option<String>,
    camera: Option<CameraReport>,
    want: CameraRequest,
    stats: Option<Stats>,
    picture: Option<(u32, u32)>,
    use_tailscale: bool,
    use_local: bool,
    prefer: Option<Via>,
    tailscale: Option<tailscale::Status>,
    lan: Option<Ipv4Addr>,
    can_close_code: bool,
    webcam: Webcam,
    firewall_blocks: bool,
    starts_with_windows: bool,
    /// The packaged version, which is also what the updater compares.
    version: String,
    update: updater::Status,
    updates_itself: bool,
    capture: Capture,
    /// Where OBS finds the feed, while it is on.
    feed: Option<String>,
    feed_watched: bool,
}
fn no_webcam() -> Webcam {
    Webcam { status: WebcamStatus::Missing, in_use: false, problem: None, name: APP_NAME.into() }
}
impl Default for UiState {
    fn default() -> Self {
        Self {
            app: APP_NAME.into(),
            linux: cfg!(target_os = "linux"),
            phase: Phase::Connecting,
            problem: None,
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
            version: String::new(),
            update: updater::Status::start(),
            updates_itself: true,
            capture: Capture::default(),
            feed: None,
            feed_watched: false,
        }
    }
}

struct Conn {
    id: u64,
    device: Device,
    out: UnboundedSender<ServerMsg>,
    report: CameraReport,
    session: Option<Session>,
    run: u64,
    stats: Option<Stats>,
    picture: bool,
    had: bool,
    weak: bool,
    meter: WeakMeter,
}
struct Lost {
    device: Device,
    report: CameraReport,
    at: Instant,
}

pub struct Control {
    app: AppHandle,
    tx: UnboundedSender<Input>,
    store: Store,
    engine: Arc<Engine>,
    latest: Arc<Mutex<UiState>>,
    access: Arc<Access>,
    certs: Arc<Certificates>,
    ca: LocalCa,
    server: Server,
    set: Settings,
    conn: Option<Conn>,
    lost: Option<Lost>,
    runs: u64,
    last_device: Option<String>,
    code: Option<Code>,
    show_code: bool,
    steps: Option<Steps>,
    steps_open: bool,
    /// Shown as a notice. `blocked` also stops the server from starting until the user retries.
    problem: Option<String>,
    blocked: Option<String>,
    /// An approved phone that has not started its camera yet.
    expecting: Option<Instant>,
    tailscale: Option<tailscale::Status>,
    asked_tailscale: Option<Instant>,
    certificate: Option<Instant>,
    fetching: bool,
    bound: Vec<SocketAddr>,
    lan: Option<Ipv4Addr>,
    issued_for: Option<Ipv4Addr>,
    issued: Option<Instant>,
    test: Option<u16>,
    webcam: Webcam,
    webcam_checked: Instant,
    keeping: Arc<AtomicBool>,
    firewall_blocks: bool,
    allowing: bool,
    starts_with_windows: bool,
    update: updater::Status,
    ready: Option<Box<updater::Ready>>,
    update_due: Instant,
    feed: Feed,
    feed_watched: bool,
    was_live: bool,
    capture: Capture,
    starting: bool,
    newest: Option<PathBuf>,
    choosing: bool,
    closing: bool,
    /// Settings changed since they were last written. Dragging a slider changes them many times per second.
    dirty: bool,
}

impl Control {
    pub fn start(
        app: AppHandle,
        store: Store,
        engine: Arc<Engine>,
        latest: Arc<Mutex<UiState>>,
    ) -> Result<UnboundedSender<Input>> {
        let (tx, mut rx) = unbounded_channel();
        let access = Arc::new(Access::open(Some(store.path("phones.json")))?);
        let certs = Arc::new(Certificates::default());
        let ca = LocalCa::open(&store.path("certificates"))?;
        let (etx, mut erx) = unbounded_channel();
        let server = Server::new(access.clone(), certs.clone(), ca.der.clone(), phone_page(), etx)?;
        let mut set: Settings = store.load("settings.json").unwrap_or_default();
        let new_key = set.feed_key.is_none();
        let (ftx, mut frx) = unbounded_channel();
        let feed = Feed::new(
            set.feed_key.get_or_insert_with(feed::new_key).clone(),
            include_str!("../../../obs/index.html"),
            ftx,
        );
        // Automated runs stay on this PC: loopback only, on their own port.
        let test = std::env::var("IRIS_LOOPBACK_PORT").ok().and_then(|p| p.parse().ok());
        let mut c = Self {
            app,
            tx: tx.clone(),
            store,
            engine,
            latest,
            access,
            certs,
            ca,
            server,
            set,
            conn: None,
            lost: None,
            runs: 0,
            last_device: None,
            code: None,
            show_code: false,
            steps: None,
            steps_open: false,
            problem: None,
            blocked: None,
            expecting: None,
            tailscale: None,
            asked_tailscale: None,
            certificate: None,
            fetching: false,
            bound: vec![],
            lan: None,
            issued_for: None,
            issued: None,
            test,
            webcam: no_webcam(),
            webcam_checked: Instant::now(),
            keeping: Default::default(),
            firewall_blocks: false,
            allowing: false,
            starts_with_windows: system::starts_at_sign_in(),
            update: updater::Status::start(),
            ready: None,
            update_due: Instant::now() + updater::FIRST,
            feed,
            feed_watched: false,
            was_live: false,
            capture: Capture::default(),
            starting: false,
            newest: None,
            choosing: false,
            closing: false,
            dirty: new_key,
        };
        let (ev, tick, fed) = (tx.clone(), tx.clone(), tx.clone());
        tauri::async_runtime::spawn(async move {
            while let Some(e) = frx.recv().await {
                if fed.send(Input::Feed(e)).is_err() {
                    break;
                }
            }
        });
        tauri::async_runtime::spawn(async move {
            while let Some(e) = erx.recv().await {
                if ev.send(Input::Server(e)).is_err() {
                    break;
                }
            }
        });
        tauri::async_runtime::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_secs(1));
            loop {
                t.tick().await;
                if tick.send(Input::Tick).is_err() {
                    break;
                }
            }
        });
        {
            let (tx, folder) = (c.tx.clone(), c.folder());
            std::thread::spawn(move || {
                let v = record::rescue(&folder, &format!("{APP_NAME} "));
                if !v.is_empty() {
                    let _ = tx.send(Input::Rescued(v));
                }
            });
        }
        // Test runs leave the real webcam alone unless told otherwise.
        if test.is_none() || std::env::var_os("IRIS_WEBCAM").is_some() {
            c.webcam.status = WebcamStatus::Working;
            let named = c.tx.clone();
            c.webcam_job(move || {
                let r = match webcam::installed() {
                    webcam::Installed::No => return Ok(Some(WebcamStatus::Missing)),
                    webcam::Installed::Outdated => WebcamStatus::Outdated,
                    webcam::Installed::Yes => WebcamStatus::Ready,
                };
                let _ = named.send(Input::WebcamName(webcam::ensure(APP_NAME)?));
                Ok(Some(r))
            });
            let (tx, engine) = (tx.clone(), c.engine.clone());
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
        tauri::async_runtime::spawn(async move {
            c.server.set_want(c.set.want.clone());
            if c.set.feed {
                c.open_feed();
            }
            while let Some(i) = rx.recv().await {
                c.handle(i);
                c.publish();
            }
        });
        Ok(tx)
    }

    fn save(&mut self) {
        if let Err(e) = self.store.save("settings.json", &self.set) {
            self.problem = Some(format!("Settings could not be saved: {e}"));
        }
    }
    /// `None` from the job means the user declined, so nothing changed.
    fn webcam_job(&self, f: impl FnOnce() -> Result<Option<WebcamStatus>> + Send + 'static) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Input::Webcam(f()));
        });
    }
    fn send(&self, m: ServerMsg) {
        if let Some(c) = &self.conn {
            let _ = c.out.send(m);
        }
    }
    fn want_changed(&mut self) {
        self.server.set_want(self.set.want.clone());
        self.send(ServerMsg::Want(self.set.want.clone()));
        self.dirty = true;
    }

    fn handle(&mut self, i: Input) {
        match i {
            Input::Ui(c) => self.ui(c),
            Input::Server(e) => self.phone(e),
            Input::Media { run, event } => self.media(run, event),
            Input::Tailscale(s) => {
                self.tailscale = Some(s);
                self.network();
            }
            Input::Certificate(name, r) => {
                self.fetching = false;
                match r {
                    Ok(k) => {
                        self.certs.set_tailscale(&name, k);
                        self.certificate = Some(Instant::now());
                        self.blocked = None;
                        self.network();
                    }
                    Err(e) => self.blocked = Some(format!("Tailscale didn't provide a certificate. {e:#}")),
                }
            }
            Input::Webcam(r) => {
                let before = match webcam::installed() {
                    webcam::Installed::No => WebcamStatus::Missing,
                    webcam::Installed::Outdated => WebcamStatus::Outdated,
                    webcam::Installed::Yes => WebcamStatus::Ready,
                };
                (self.webcam.status, self.webcam.problem) = match r {
                    Ok(s) => (s.unwrap_or(before), None),
                    Err(e) => (before, Some(format!("{e:#}"))),
                };
            }
            Input::WebcamUse(on) => self.webcam.in_use = on,
            Input::Feed(FeedEvent::Watched(on)) => {
                self.feed_watched = on;
                let input = self.feed.input();
                self.engine.set_stream(
                    on.then(|| Arc::new(move |key, time, h264: &[u8]| input.picture(key, time, h264)) as _),
                );
            }
            Input::Feed(FeedEvent::Fresh) => self.engine.refresh_stream(),
            Input::Look => {}
            Input::Update(s) => self.update = s,
            Input::UpdateReady(r) => {
                self.update = updater::Status::Ready { version: r.version() };
                self.ready = Some(r);
            }
            Input::UpdateRefused(r) => {
                self.problem = Some(format!("{} did not start the update.", system::NAME));
                self.update = updater::Status::Ready { version: r.version() };
                self.ready = Some(r);
            }
            Input::WebcamName(n) => self.webcam.name = n,
            Input::Firewall(r) => {
                self.allowing = false;
                if let Err(e) = r {
                    self.problem = Some(format!("{e:#}"));
                }
                self.firewall_blocks = system::firewall_blocks();
            }
            Input::Started(r) => {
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
                            return self.app.exit(0);
                        }
                    }
                }
            }
            Input::Record(RecordEvent::Seconds(s)) => self.capture.seconds = s,
            Input::Record(RecordEvent::Done(r)) => {
                (self.capture.recording, self.capture.seconds) = (Recording::Off, 0);
                match r {
                    Ok(p) => self.captured(p),
                    Err(e) => self.problem = Some(format!("The recording was not saved. {e:#}")),
                }
                if self.closing {
                    return self.app.exit(0);
                }
            }
            Input::Rescued(v) => {
                for p in v {
                    self.captured(p)
                }
            }
            Input::Snapshot(r) => match r {
                Ok(p) => self.captured(p),
                Err(e) => self.problem = Some(format!("The snapshot was not saved. {e:#}")),
            },
            Input::Folder(r) => {
                self.choosing = false;
                match r {
                    Ok(Some(p)) => {
                        self.set.folder = Some(p);
                        self.newest = None;
                        self.save();
                    }
                    Ok(None) => {}
                    Err(e) => self.problem = Some(format!("The folder can't be used. {e:#}")),
                }
            }
            Input::Close => {
                if self.capture.recording == Recording::Off {
                    if self.dirty {
                        self.save();
                    }
                    return self.app.exit(0);
                }
                self.closing = true;
                self.stop_recording();
            }
            Input::Tick => {
                self.watch_space();
                if self.test.is_none() && self.conn.is_none() {
                    self.firewall_blocks = system::firewall_blocks();
                }
                self.keep_webcam();
                if !self.set.manual_updates && Instant::now() > self.update_due {
                    self.check_updates();
                }
                if std::mem::take(&mut self.dirty) {
                    self.save()
                }
                self.network()
            }
        }
        if self.phase() == Phase::Waiting {
            self.lost = None;
            self.renew_code()
        } else if self.code.take().is_some() {
            self.access.cancel_token()
        }
    }

    fn ui(&mut self, c: Command) {
        match c {
            Command::Use { via } => {
                match via {
                    Via::Tailscale => self.set.tailscale = true,
                    Via::Local => self.set.local = true,
                }
                (self.set.prefer, self.code, self.show_code) = (Some(via), None, true);
                self.steps_open = via == Via::Local && !self.set.certificate_done;
                self.save();
                self.asked_tailscale = None;
                self.network();
            }
            Command::ShowCode { via } => {
                if via.is_some() {
                    self.set.prefer = via;
                    self.save();
                }
                self.show_code = true;
                self.code = None;
            }
            Command::HideCode => (self.show_code, self.steps_open, self.expecting) = (false, false, None),
            Command::CertificateSteps { open } => {
                self.steps_open = open;
                if !open {
                    self.set.certificate_done = true;
                    self.save();
                }
                self.network();
            }
            Command::Decide { id, allow } => {
                let done = self.access.decide(&id, allow, unix_now());
                self.expecting = (done && allow).then(Instant::now);
                self.show_code = !allow;
            }
            Command::Rename { id, name } => self.note(|a| a.rename(&id, &name)),
            Command::Revoke { id } => {
                self.note(|a| a.revoke(&id));
                if self.lost.as_ref().is_some_and(|l| l.device.id == id) {
                    self.lost = None;
                }
                self.engine.clear();
            }
            Command::Mode { mode } => {
                self.set.want.set_mode(mode);
                self.want_changed();
            }
            Command::Size { width, height, fps } => {
                let w = &mut self.set.want;
                (w.width, w.height, w.fps) = (width, height, fps.clamp(15, 60));
                self.want_changed();
            }
            Command::Camera { lens, zoom, torch, white_balance_locked } => {
                let w = &mut self.set.want;
                // Zoom belongs to a lens, so a new lens starts at its own default.
                if lens.is_some() && lens != w.lens {
                    (w.lens, w.zoom, w.torch) = (lens, None, false);
                }
                if zoom.is_some() {
                    w.zoom = zoom
                }
                w.torch = torch.unwrap_or(w.torch);
                w.white_balance_locked = white_balance_locked.unwrap_or(w.white_balance_locked);
                self.want_changed();
            }
            Command::WebcamSetUp | Command::WebcamRemove if self.webcam.status == WebcamStatus::Working => {}
            Command::WebcamSetUp => {
                (self.webcam.status, self.webcam.problem) = (WebcamStatus::Working, None);
                let w = self.window();
                let named = self.tx.clone();
                self.webcam_job(move || {
                    let r = webcam::elevate("--webcam-install", w);
                    // Whatever happened, a camera that is still installed comes back.
                    if webcam::installed() != webcam::Installed::No {
                        let _ = named.send(Input::WebcamName(webcam::ensure(APP_NAME)?));
                    }
                    Ok(r?.then_some(WebcamStatus::Ready))
                });
            }
            Command::WebcamRemove => {
                (self.webcam.status, self.webcam.problem) = (WebcamStatus::Working, None);
                let w = self.window();
                // Nothing is touched before Windows has the user's yes.
                self.webcam_job(move || match webcam::elevate("--webcam-remove", w) {
                    Ok(true) => Ok(Some(WebcamStatus::Missing)),
                    r => {
                        if webcam::installed() != webcam::Installed::No {
                            webcam::ensure(APP_NAME)?;
                        }
                        r.map(|_| None)
                    }
                });
            }
            Command::FirewallAllow => {
                if !self.allowing {
                    self.allowing = true;
                    let (tx, w) = (self.tx.clone(), self.window());
                    std::thread::spawn(move || {
                        let _ = tx.send(Input::Firewall(system::firewall_ask(w)));
                    });
                }
            }
            Command::Connection { via, on } => {
                let (ts, local) = match via {
                    Via::Tailscale => (on, self.set.local),
                    Via::Local => (self.set.tailscale, on),
                };
                if !ts && !local {
                    return;
                }
                (self.set.tailscale, self.set.local, self.code) = (ts, local, None);
                if !on && self.set.prefer == Some(via) {
                    self.set.prefer = Some(if via == Via::Local { Via::Tailscale } else { Via::Local });
                }
                if !on && via == Via::Local {
                    self.steps_open = false;
                }
                self.asked_tailscale = None;
                self.save();
                self.network();
            }
            Command::StartWithWindows { on } => {
                if let Err(e) = system::start_at_sign_in(on) {
                    self.problem = Some(format!("{} did not accept the change. {e:#}", system::NAME));
                }
                self.starts_with_windows = system::starts_at_sign_in();
            }
            Command::Feed { on } => {
                self.set.feed = on;
                self.save();
                if on {
                    self.open_feed()
                } else {
                    self.feed.close()
                }
            }
            Command::Open { what } => match what {
                Place::Source => system::open(SOURCE),
                Place::Releases => system::open(&format!("{SOURCE}/releases")),
                Place::Data => system::open(&self.store.path("").to_string_lossy()),
            },
            Command::UpdateCheck => self.check_updates(),
            Command::UpdateInstall if self.capture.recording != Recording::Off => {
                self.problem = Some("Stop the recording first.".into())
            }
            Command::UpdateInstall => {
                if let Some(r) = self.ready.take() {
                    // Installing ends this program at once.
                    if std::mem::take(&mut self.dirty) {
                        self.save();
                    }
                    self.update = updater::Status::Installing { version: r.version() };
                    updater::install(r, self.tx.clone());
                }
            }
            Command::UpdateByItself { on } => {
                self.set.manual_updates = !on;
                self.save();
            }
            Command::Record { on: true } => self.start_recording(),
            Command::Record { on: false } => self.stop_recording(),
            Command::Snapshot => {
                self.problem = None;
                let (engine, folder, tx) = (self.engine.clone(), self.folder(), self.tx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(Input::Snapshot((|| {
                        let (w, h, px) = engine.snapshot()?.context("There is no picture.")?;
                        std::fs::create_dir_all(&folder)?;
                        let p = capture::free_name(&folder, &system::stamp(), "png");
                        record::save_png(&p, w, h, &px)?;
                        Ok(p)
                    })()));
                });
            }
            Command::ChooseFolder => {
                if !self.choosing {
                    self.choosing = true;
                    let (w, now, tx) = (self.window(), self.folder(), self.tx.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(Input::Folder(system::pick_folder(w, &now)));
                    });
                }
            }
            Command::ShowCaptures => match &self.newest {
                Some(p) if p.exists() => system::show_file(p),
                _ => {
                    let d = self.folder();
                    let _ = std::fs::create_dir_all(&d);
                    system::open(&d.to_string_lossy());
                }
            },
            Command::Retry => {
                (self.problem, self.blocked) = (None, None);
                self.bound.clear();
                self.asked_tailscale = None;
                let _ = self.server.listen(&[], &[]);
                self.network();
            }
        }
    }
    fn open_feed(&mut self) {
        let port = self.test.map_or(FEED_PORT, |p| p + 2);
        if let Err(e) = self.feed.open(port) {
            self.problem = Some(format!("The OBS feed can't start: {e:#}. Another program may be using it."));
        }
    }
    fn folder(&self) -> PathBuf {
        capture::folder(&self.set.folder, &self.store.path(""))
    }
    fn captured(&mut self, p: PathBuf) {
        self.capture.saved = p.file_name().map(|n| n.to_string_lossy().into_owned());
        self.capture.count += 1;
        self.newest = Some(p);
    }
    fn fps(&self) -> u32 {
        if self.conn.as_ref().and_then(|c| c.stats.as_ref()).is_some_and(|s| s.fps > 45.0) {
            60
        } else {
            30
        }
    }
    fn start_recording(&mut self) {
        if self.capture.recording != Recording::Off
            || self.closing
            || !matches!(self.phase(), Phase::Live | Phase::Weak)
        {
            return;
        }
        self.problem = None;
        let (folder, fps, tx, engine) = (self.folder(), self.fps(), self.tx.clone(), self.engine.clone());
        (self.capture.recording, self.capture.seconds, self.starting) = (Recording::On, 0, true);
        std::thread::spawn(move || {
            let done = tx.clone();
            let _ = done.send(Input::Started((|| {
                std::fs::create_dir_all(&folder)?;
                if record::free(&folder).is_some_and(|f| f < 2 * capture::FULL) {
                    anyhow::bail!("The disk is full.")
                }
                engine.start_recording(&capture::free_name(&folder, &system::stamp(), "mp4"), fps, move |e| {
                    let _ = tx.send(Input::Record(e));
                })
            })()));
        });
    }
    fn stop_recording(&mut self) {
        if !matches!(self.capture.recording, Recording::On | Recording::Paused) {
            return;
        }
        self.capture.recording = Recording::Saving;
        if !self.starting {
            self.engine.stop_recording();
        }
    }
    fn watch_space(&mut self) {
        let folder = self.folder();
        self.capture.room = self.engine.size().and_then(|p| capture::room(&folder, p, self.fps()));
        self.capture.low = capture::low(self.capture.room);
        self.capture.folder = folder.to_string_lossy().into_owned();
        if matches!(self.capture.recording, Recording::On | Recording::Paused)
            && record::free(&folder).is_some_and(|f| f < capture::FULL)
        {
            self.stop_recording();
            self.problem = Some("The disk is full. The recording was stopped and saved.".into());
        }
    }
    /// A lost or paused phone pauses the recording. One that stays away ends it.
    fn follow_phone(&mut self) {
        if !matches!(self.capture.recording, Recording::On | Recording::Paused) {
            return;
        }
        self.capture.recording = match &self.conn {
            Some(c) if c.picture => Recording::On,
            None if self.lost.is_none() => return self.stop_recording(),
            _ => Recording::Paused,
        };
    }
    fn check_updates(&mut self) {
        self.update_due = Instant::now() + updater::EVERY;
        if !self.update.may_check() {
            return;
        }
        self.update = updater::Status::Checking;
        updater::check(self.app.clone(), self.tx.clone());
    }
    /// Windows forgets the camera's plain name when its camera service restarts. Checked now and then, never while an app uses it.
    fn keep_webcam(&mut self) {
        // Names it could not restore are tried less often.
        let wait = if self.webcam.name == APP_NAME { 20 } else { 600 };
        if self.webcam.status != WebcamStatus::Ready
            || self.webcam.in_use
            || self.webcam_checked.elapsed().as_secs() < wait
            || self.keeping.swap(true, SeqCst)
        {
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
    fn window(&self) -> isize {
        self.app.get_webview_window("main").map_or(0, |w| system::handle(&w))
    }
    fn note(&mut self, f: impl FnOnce(&Access) -> Result<()>) {
        if let Err(e) = f(&self.access) {
            self.problem = Some(format!("The list of phones could not be saved. {e:#}"));
        }
    }

    fn phone(&mut self, e: Event) {
        match e {
            Event::PairRequested(_) => {}
            Event::PairDone(_) => self.show_code = false,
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
                                std::net::IpAddr::V4(v) => Some(v),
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
                        // The phone has its own lens, zoom and torch controls, so the PC follows them.
                        if r.status == CameraStatus::Live
                            && r.lens.is_some()
                            && (r.chosen_here || r.lens != self.set.want.lens)
                        {
                            let w = &mut self.set.want;
                            (w.lens, w.zoom, w.torch) = (r.lens.clone(), r.zoom, r.torch);
                            self.server.set_want(self.set.want.clone());
                            self.dirty = true;
                        }
                        self.conn.as_mut().unwrap().report = r;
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

    fn media(&mut self, run: u64, e: SessionEvent) {
        let Some(c) = self.conn.as_mut().filter(|c| c.run == run) else { return };
        match e {
            SessionEvent::Picture => {
                (c.picture, c.had) = (true, true);
                self.problem = None;
                let _ = self.engine.show(true);
            }
            SessionEvent::Stats(s) => {
                c.picture = c.had && s.fps > 0.0;
                let expected = if c.report.fps > 0.0 {
                    c.report.fps.min(self.set.want.fps as f64)
                } else {
                    self.set.want.fps as f64
                };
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

    /// Follows changing addresses, and keeps certificates fresh.
    fn network(&mut self) {
        if let Some(port) = self.test {
            self.lan = Some(Ipv4Addr::LOCALHOST);
            if self.set.local && self.bound.is_empty() {
                self.open(vec![(Ipv4Addr::LOCALHOST, port).into()], vec![])
            }
            return self.offer_steps();
        }
        self.lan = net::lan_ip();
        let mut addrs: Vec<SocketAddr> = vec![];
        let mut names = vec![];
        if self.set.local {
            addrs.extend(self.lan.map(|ip| SocketAddr::from((ip, HTTPS_PORT))));
        }
        if self.set.tailscale {
            let ready = matches!(self.tailscale, Some(tailscale::Status::Ready { .. }));
            if self.asked_tailscale.is_none_or(|t| t.elapsed() > Duration::from_secs(if ready { 60 } else { 5 })) {
                self.asked_tailscale = Some(Instant::now());
                let tx = self.tx.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let _ = tx.send(Input::Tailscale(tailscale::status()));
                });
            }
            if let Some(tailscale::Status::Ready { name, ip }) = &self.tailscale {
                // Tailscale renews by itself; asking twice a day picks the new certificate up.
                if !self.fetching
                    && self.blocked.is_none()
                    && self.certificate.is_none_or(|t| t.elapsed() > Duration::from_secs(12 * 3600))
                {
                    self.fetching = true;
                    let (tx, name) = (self.tx.clone(), name.clone());
                    tauri::async_runtime::spawn_blocking(move || {
                        let r = tailscale::certificate(&name);
                        let _ = tx.send(Input::Certificate(name, r));
                    });
                }
                if self.certificate.is_some() {
                    addrs.push((*ip, HTTPS_PORT).into());
                    names.push(name.clone());
                }
            }
        }
        let stale = self.set.local
            && self.lan.is_some()
            && (self.issued_for != self.lan
                || self.issued.is_none_or(|t| t.elapsed() > Duration::from_secs(24 * 3600)));
        if self.blocked.is_none() && (stale || !same(&addrs, &self.bound)) {
            self.open(addrs, names)
        }
        self.offer_steps();
    }
    fn open(&mut self, addrs: Vec<SocketAddr>, names: Vec<String>) {
        if self.set.local {
            if let Some(ip) = self.lan {
                match self.ca.issue(&[ip]) {
                    Ok(k) => {
                        self.certs.set_local(k);
                        (self.issued_for, self.issued) = (Some(ip), Some(Instant::now()));
                    }
                    Err(e) => {
                        self.blocked = Some(format!("The certificate could not be made. {e:#}"));
                        return;
                    }
                }
            }
        }
        match self.server.listen(&addrs, &names) {
            Ok(_) => {
                if !same(&addrs, &self.bound) {
                    self.code = None
                }
                self.bound = addrs;
            }
            Err(e) => {
                self.bound.clear();
                self.blocked = Some(format!(
                    "{APP_NAME} can't open its phone connection: {e:#}. Another program may be using it."
                ));
            }
        }
    }
    /// The certificate download only exists while its steps are on screen.
    fn offer_steps(&mut self) {
        let port = if self.test.is_some() { 0 } else { CERT_PORT };
        let Some(ip) = self.lan.filter(|_| self.steps_open) else {
            if self.steps.take().is_some() {
                let _ = self.server.offer_certificate(None);
            }
            return;
        };
        if self.steps.as_ref().is_some_and(|s| s.url.contains(&format!("//{ip}:"))) {
            return;
        }
        match self.server.offer_certificate(Some((ip, port).into())) {
            Ok(Some(at)) => {
                let url = format!("http://{at}/ca/{}", self.access.issue_setup_token(unix_now()));
                self.steps = Some(Steps { qr: qr_svg(&url), url, name: self.ca.name.clone() });
            }
            Ok(None) => {}
            Err(e) => {
                self.steps_open = false;
                self.problem = Some(format!("The certificate can't be offered to the phone: {e:#}."));
            }
        }
    }

    fn renew_code(&mut self) {
        let now = unix_now();
        if self.steps_open {
            return;
        }
        if self.code.as_ref().is_some_and(|c| now + 5 < c.expires) {
            return;
        }
        let ts = self.bound.iter().find(|a| matches!(a.ip(), std::net::IpAddr::V4(v) if net::is_tailscale(v)));
        let local = self.bound.iter().find(|a| Some(a.ip()) == self.lan.map(Into::into));
        let ts = ts.and_then(|a| match &self.tailscale {
            Some(tailscale::Status::Ready { name, .. }) => Some((format!("{name}:{}", a.port()), Via::Tailscale)),
            _ => None,
        });
        let local = local.map(|a| (a.to_string(), Via::Local));
        // Shows the chosen way even while it is not ready, instead of silently using the other one.
        let Some((host, via)) = (match self.set.prefer {
            Some(Via::Tailscale) => ts,
            Some(Via::Local) => local,
            None => ts.or(local),
        }) else {
            self.code = None;
            return;
        };
        let (token, expires) = self.access.issue_token(now);
        let url = format!("https://{host}/pair/{token}");
        self.code = Some(Code { qr: qr_svg(&url), url, via, expires });
    }

    fn link(&self) -> Link {
        match (&self.conn, &self.lost) {
            (Some(c), _) => {
                Link::Open { camera: c.report.status, picture: c.picture, had_picture: c.had, weak: c.weak }
            }
            (None, Some(l)) => Link::Lost { camera: l.report.status, secs: l.at.elapsed().as_secs() },
            // Long enough to find and press the button on the phone.
            _ if self.expecting.is_some_and(|t| t.elapsed().as_secs() < LOST_SECS) => {
                Link::Open { camera: CameraStatus::Starting, picture: false, had_picture: false, weak: false }
            }
            _ => Link::None,
        }
    }
    fn phase(&self) -> Phase {
        phase(&Facts {
            set_up: self.set.tailscale || self.set.local,
            server_failed: self.blocked.is_some() && self.bound.is_empty(),
            approval: self.access.pending(unix_now()).is_some(),
            show_code: self.show_code || self.steps_open,
            link: self.link(),
        })
    }

    fn publish(&mut self) {
        self.follow_phone();
        let live = matches!(self.phase(), Phase::Live | Phase::Weak);
        self.engine.set_webcam(live);
        // OBS shows what is behind the feed then, never a frozen picture.
        if std::mem::replace(&mut self.was_live, live) != live {
            if live {
                self.engine.refresh_stream()
            } else {
                self.feed.input().blank()
            }
        }
        let device = self.conn.as_ref().map(|c| &c.device).or(self.lost.as_ref().map(|l| &l.device));
        let s = UiState {
            app: APP_NAME.into(),
            linux: cfg!(target_os = "linux"),
            phase: self.phase(),
            problem: self.blocked.clone().or(self.problem.clone()),
            code: self.code.clone(),
            steps: self.steps.clone(),
            approval: self.access.pending(unix_now()),
            devices: self.access.devices(),
            connected: device.map(|d| d.id.clone()),
            camera: self.conn.as_ref().map(|c| c.report.clone()),
            want: self.set.want.clone(),
            stats: self.conn.as_ref().and_then(|c| c.stats.clone()),
            picture: self.engine.size(),
            use_tailscale: self.set.tailscale,
            use_local: self.set.local,
            prefer: self.set.prefer,
            tailscale: self.tailscale.clone(),
            lan: self.lan,
            can_close_code: self.conn.is_some() || self.lost.is_some(),
            webcam: self.webcam.clone(),
            firewall_blocks: self.firewall_blocks,
            starts_with_windows: self.starts_with_windows,
            version: self.app.package_info().version.to_string(),
            update: self.update.clone(),
            updates_itself: !self.set.manual_updates,
            capture: self.capture.clone(),
            feed: self.feed.url(),
            feed_watched: self.feed_watched,
        };
        let mut old = self.latest.lock().unwrap();
        if *old != s {
            *old = s.clone();
            drop(old);
            let _ = self.app.emit("state", s);
        }
    }
}

fn same(a: &[SocketAddr], b: &[SocketAddr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// Style and script go into the document itself, so nothing has to be served to a phone that is not paired yet.
fn phone_page() -> Page {
    let page = include_str!("../../../phone/index.html")
        .replace("/*{{CSS}}*/", include_str!("../../../phone/phone.css"))
        .replace("/*{{JS}}*/", include_str!("../../../phone/phone.js"));
    Page {
        html: Box::leak(page.into_boxed_str()),
        worker: include_str!("../../../phone/worker.js"),
        icon: include_bytes!("../../../phone/icon.png"),
    }
}
