//! Owns everything that changes over time. All inputs arrive in one queue, so there is no shared state to lock,
//! and the interface gets one complete description of what to show.
mod journal;
mod network;
mod phone;
mod recording;
mod restart;
mod settings;
mod state;
mod updates;
mod webcam;
mod window;

pub use state::UiState;

use crate::{
    capture::{Capture, Choice},
    log_file,
    store::Store,
    system, updater,
};
use anyhow::Result;
use iris_core::{
    certs::*,
    feed::{self, Feed, FeedEvent},
    pairing::*,
    phase::*,
    protocol::*,
    server::*,
    tailscale, unix_now, APP_NAME, FEED_PORT,
};
use iris_media::{record::RecordEvent, Engine, SessionEvent};
use phone::{Conn, Lost};
use restart::Again;
use serde::Deserialize;
use settings::{Settings, Via};
use state::{Code, Steps};
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use ts_rs::TS;
use webcam::{no_webcam, Webcam, WebcamStatus};
use window::Shell;

/// What the interface can ask for.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(optional_fields)]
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
    /// Back to the first question. Only before the first phone is paired, or after `SetUpAgain`.
    StartOver,
    /// Shows the setup again. Everything saved stays, and until a phone connects `HideCode` goes back.
    SetUpAgain,
    /// Forgets everything except recordings and snapshots, like a first start.
    Reset,
    /// The phone trusts the local certificate now, or the user wants to see the steps again.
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
    /// Whether closing the window leaves the app in the tray.
    KeepRunning {
        on: bool,
    },
    /// The answer to `askClose`. Without `keep` the window stays open.
    Close {
        keep: Option<bool>,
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
    /// How recordings and snapshots are saved from now on.
    CaptureChoice {
        choice: Choice,
    },
    /// Opens Windows' folder window.
    ChooseFolder,
    /// Opens the folder, at the newest file if there is one.
    ShowCaptures,
    Retry,
}
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "Page")]
pub enum Place {
    Source,
    Author,
    Releases,
    /// The form for a bug.
    Report,
    /// The licenses of the libraries in the app.
    Licenses,
    Data,
    /// The folder with the log, with the newest file selected.
    Log,
    TailscaleDownload,
    TailscaleDns,
}
const SOURCE: &str = "https://github.com/xbxstudios/project-iris";
const AUTHOR: &str = "https://github.com/xbxstudios";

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
    /** The page is there, so the window can be shown. */
    Drawn,
    /** From the tray, or by starting the app again. */
    Open,
    /** The window was asked to close. */
    Close,
    Quit,
    /** Whether the desktop shows the tray icon. */
    Tray(bool),
    Tick,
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
    again: Option<Again>,
    steps: Option<Steps>,
    steps_open: bool,
    /// When the code of the steps stops working.
    steps_until: u64,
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
    shell: Shell,
    /// Settings changed since they were last written. Dragging a slider changes them many times per second.
    dirty: bool,
}

impl Control {
    pub fn start(
        app: AppHandle,
        store: Store,
        engine: Arc<Engine>,
        latest: Arc<Mutex<UiState>>,
        quiet: bool,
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
            again: None,
            steps: None,
            steps_open: false,
            steps_until: 0,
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
            shell: Shell::default(),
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
        // The app was closed in the middle of setting up the first phone.
        c.steps_open = c.set.needs_steps() && c.access.devices().is_empty();
        c.rescue();
        c.start_window(quiet);
        // Entries from before the quiet start open the window.
        if test.is_none() && c.starts_with_windows {
            let _ = system::start_at_sign_in(true);
        }
        // Test runs leave the real webcam alone unless told otherwise.
        if test.is_none() || std::env::var_os("IRIS_WEBCAM").is_some() {
            c.start_webcam();
        }
        tauri::async_runtime::spawn(async move {
            c.server.set_want(c.set.want.clone());
            if c.set.feed {
                c.open_feed();
            }
            while let Some(i) = rx.recv().await {
                // The answer to an earlier action is over. Published on its own, so that the same problem is told again.
                if matches!(i, Input::Ui(_)) && c.problem.take().is_some() {
                    c.publish();
                }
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

    fn handle(&mut self, i: Input) {
        match i {
            Input::Ui(c) => self.ui(c),
            Input::Server(e) => self.phone(e),
            Input::Media { run, event } => self.media(run, event),
            Input::Tailscale(s) => {
                self.tailscale = Some(s);
                self.network();
            }
            Input::Certificate(name, r) => self.certificate_came(name, r),
            Input::Webcam(r) => self.webcam_done(r),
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
            Input::UpdateReady(r) => self.update_ready(r),
            Input::UpdateRefused(r) => self.update_refused(r),
            Input::WebcamName(n) => self.webcam.name = n,
            Input::Firewall(r) => self.firewall_done(r),
            Input::Started(r) => self.recording_started(r),
            Input::Record(RecordEvent::Seconds(s)) => self.capture.seconds = s,
            Input::Record(RecordEvent::Done(r)) => self.recording_done(r),
            Input::Rescued(v) => {
                for p in v {
                    self.captured(p)
                }
            }
            Input::Snapshot(r) => match r {
                Ok(p) => self.captured(p),
                Err(e) => self.problem = Some(format!("The snapshot was not saved. {e:#}")),
            },
            Input::Folder(r) => self.folder_chosen(r),
            Input::Drawn => self.drawn(),
            Input::Open => self.open_window(),
            Input::Close => self.close_window(),
            Input::Quit => self.quit(),
            Input::Tray(shown) => self.shell.tray = shown,
            Input::Tick => {
                self.watch_window();
                self.watch_space();
                if self.test.is_none() && self.conn.is_none() {
                    self.firewall_blocks = system::firewall_blocks();
                }
                self.keep_webcam();
                self.check_updates_when_due();
                if std::mem::take(&mut self.dirty) {
                    self.save()
                }
                self.network()
            }
        }
        if self.phase() == Phase::Waiting {
            self.lost = None;
            self.renew_code()
        } else if self.phase() != Phase::Approval && self.code.take().is_some() {
            // While a number is on screen the code stays: the phone may open the same link again in another browser.
            self.access.cancel_token()
        }
    }

    fn ui(&mut self, c: Command) {
        match c {
            Command::Use { via } => {
                self.set.choose(via);
                (self.code, self.show_code) = (None, true);
                self.steps_open = self.set.needs_steps();
                if let Some(a) = &mut self.again {
                    a.chosen = true;
                    // The phone in the user's hand may be a new one. One that trusts this PC already goes straight on.
                    self.steps_open = via == Via::Local;
                }
                self.save();
                self.asked_tailscale = None;
                self.network();
            }
            Command::ShowCode { via } => {
                if via.is_some() {
                    self.set.prefer = via;
                    self.save();
                }
                (self.code, self.show_code, self.steps_open) = (None, true, self.set.needs_steps());
                self.offer_steps();
            }
            Command::HideCode => {
                self.set_up_left();
                (self.show_code, self.steps_open, self.expecting) = (false, false, None);
                self.offer_steps();
            }
            Command::StartOver => {
                match &mut self.again {
                    Some(a) => {
                        a.chosen = false;
                        self.set.set_ways(a.before);
                    }
                    None if self.access.devices().is_empty() => self.set.start_over(),
                    None => return,
                }
                (self.show_code, self.steps_open, self.expecting) = (false, false, None);
                (self.problem, self.blocked) = (None, None);
                self.save();
                self.network();
            }
            Command::SetUpAgain => self.set_up_again(),
            Command::Reset => self.reset(),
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
                if done && allow {
                    self.set_up_done();
                }
                // It got here over the home network's secure page, so it trusts the certificate.
                if done && allow && self.steps_open {
                    (self.steps_open, self.set.certificate_done) = (false, true);
                    self.save();
                    self.offer_steps();
                }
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
                phone::change(&mut self.set.want, lens, zoom, torch, white_balance_locked);
                self.want_changed();
            }
            Command::WebcamSetUp => self.set_up_webcam(),
            Command::WebcamRemove => self.remove_webcam(),
            Command::FirewallAllow => self.allow_firewall(),
            Command::Connection { via, on } => {
                if !self.set.connect(via, on) {
                    return;
                }
                self.code = None;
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
            Command::KeepRunning { on } => {
                self.set.keep_running = Some(on);
                self.save();
            }
            Command::Close { keep } => self.close_answered(keep),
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
                Place::Author => system::open(AUTHOR),
                Place::Releases => system::open(&format!("{SOURCE}/releases")),
                Place::Report => system::open(&format!("{SOURCE}/issues/new?template=bug.yml")),
                // The app carries the text, so that it is there without an installer too.
                Place::Licenses => {
                    let f = self.store.path("licenses.txt");
                    match std::fs::write(&f, include_str!("../licenses.txt")) {
                        Ok(()) => system::open(&f.to_string_lossy()),
                        Err(e) => self.problem = Some(format!("The licenses could not be opened. {e}")),
                    }
                }
                Place::TailscaleDownload => system::open("https://tailscale.com/download"),
                Place::TailscaleDns => system::open("https://login.tailscale.com/admin/dns"),
                Place::Log => {
                    // Writes the file again if somebody deleted it.
                    log::info!("the log was opened");
                    system::show_file(&log_file::path(&self.store.path("")))
                }
                Place::Data => system::open(&self.store.path("").to_string_lossy()),
            },
            Command::UpdateCheck => self.check_updates(),
            Command::UpdateInstall => self.install_update(),
            Command::UpdateByItself { on } => {
                self.set.manual_updates = !on;
                self.save();
            }
            Command::Record { on: true } => self.start_recording(),
            Command::Record { on: false } => self.stop_recording(),
            Command::Snapshot => self.snapshot(),
            Command::CaptureChoice { choice } => self.choose_capture(choice),
            Command::ChooseFolder => self.choose_folder(),
            Command::ShowCaptures => self.show_captures(),
            Command::Retry => self.retry(),
        }
    }
    fn open_feed(&mut self) {
        let port = self.test.map_or(FEED_PORT, |p| p + 2);
        if let Err(e) = self.feed.open(port) {
            self.problem = Some(format!("The OBS feed can’t start: {e:#}. Another program may be using it."));
        }
    }
    fn window(&self) -> isize {
        self.app.get_webview_window("main").map_or(0, |w| system::handle(&w))
    }
    fn note(&mut self, f: impl FnOnce(&Access) -> Result<()>) {
        if let Err(e) = f(&self.access) {
            self.problem = Some(format!("The list of phones could not be saved. {e:#}"));
        }
    }

    fn phase(&self) -> Phase {
        phase(&Facts {
            set_up: self.set.set_up() && self.again.as_ref().is_none_or(|a| a.chosen),
            server_failed: self.blocked.is_some() && self.bound.is_empty(),
            approval: self.access.pending(unix_now()).is_some(),
            show_code: self.show_code || self.steps_open,
            link: self.link(),
        })
    }

    fn publish(&mut self) {
        self.follow_phone();
        self.tell_tray();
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
            again: self.again.is_some(),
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
            tray: self.shell.tray,
            keeps_running: self.set.keep_running != Some(false),
            ask_close: self.shell.asking,
            version: self.app.package_info().version.to_string(),
            update: self.update.clone(),
            updates_itself: !self.set.manual_updates,
            capture: self.capture.clone(),
            feed: self.feed.url(),
            feed_watched: self.feed_watched,
        };
        let mut old = self.latest.lock().unwrap();
        if *old != s {
            for (level, text) in journal::news(&old, &s) {
                log::log!(level, "{text}");
            }
            *old = s.clone();
            drop(old);
            let _ = self.app.emit("state", s);
        }
    }
}

/// Style and script go into the document itself, so nothing has to be served to a phone that is not paired yet.
fn phone_page() -> Page {
    let page = include_str!("../../../phone/index.html")
        .replace("/*{{CSS}}*/", include_str!("../../../phone/phone.css"))
        .replace("/*{{JS}}*/", include_str!("../../../phone/dist/phone.js")); // made by `pnpm phone`
    let setup = include_str!("../../../phone/setup.html")
        .replace("/*{{CSS}}*/", include_str!("../../../phone/phone.css"))
        .replace("/*{{JS}}*/", include_str!("../../../phone/setup.js"));
    Page {
        html: Box::leak(page.into_boxed_str()),
        setup: Box::leak(setup.into_boxed_str()),
        worker: include_str!("../../../phone/worker.js"),
        icon: include_bytes!("../../../phone/icon.png"),
    }
}
