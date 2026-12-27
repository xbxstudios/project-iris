//! Small conversations with the Linux desktop: the video under the interface, the firewall, starting at sign-in, folders and links.
use crate::QUIET;
use anyhow::{bail, Context, Result};
use gtk::{cairo, gio, glib, prelude::*};
use iris_core::{APP_NAME, CERT_PORT, HTTPS_PORT};
use iris_media::{webcam::as_admin, Engine, Glide, Preview};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// How messages name the system.
pub const NAME: &str = "Linux";
/// For the log.
pub fn version() -> String {
    let about = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = about.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or(NAME).trim_matches('"');
    format!("{name}, {}", std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown session".into()))
}

/// Windows of other programs are reached differently here, so nothing needs this.
pub fn handle(_: &tauri::WebviewWindow) -> isize {
    0
}

struct Stage {
    area: gtk::DrawingArea,
    glide: Glide,
    /// The preview section around the picture.
    section: Glide,
    picture: Option<cairo::ImageSurface>,
    /// The blurred copy, and the same stretched over the section. Stretching takes a while, so it is kept.
    glow: Option<cairo::ImageSurface>,
    back: Option<cairo::ImageSurface>,
    visible: bool,
}
thread_local! { /// Belongs to the interface thread, like everything of GTK.
static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) }; }

/// Puts a drawing surface under the see-through interface and an engine that draws there.
pub fn engine(w: &tauri::WebviewWindow) -> Result<Engine> {
    let page = w.default_vbox()?;
    let web = page.children().pop().context("the window has no interface")?;
    let (layers, area) = (gtk::Overlay::new(), gtk::DrawingArea::new());
    page.remove(&web);
    layers.add(&area);
    layers.add_overlay(&web);
    page.pack_start(&layers, true, true, 0);
    area.connect_draw(|a, c| {
        STAGE.with_borrow_mut(|s| {
            if let Some(s) = s {
                let _ = draw(s, c, a.scale_factor() as f64);
            }
        });
        glib::Propagation::Stop
    });
    layers.show_all();
    web.grab_focus();
    STAGE.set(Some(Stage {
        area,
        glide: Glide::default(),
        section: Glide::default(),
        picture: None,
        glow: None,
        back: None,
        visible: false,
    }));

    // Only the newest picture counts. If the interface is busy, older ones are dropped instead of piling up.
    let newest = Arc::new(Mutex::new(None));
    Ok(Engine::new(Some(Box::new(move |p| {
        if !matches!(p, Preview::Picture { .. }) {
            return glib::MainContext::default().invoke(move || change(p));
        }
        if newest.lock().unwrap().replace(p).is_some() {
            return;
        }
        let newest = newest.clone();
        glib::MainContext::default().invoke(move || {
            let p = newest.lock().unwrap().take();
            if let Some(p) = p {
                change(p)
            }
        });
    })))?)
}

fn change(p: Preview) {
    STAGE.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        match p {
            Preview::Place(p) => {
                let (picture, section) = (s.glide.place(p).2, s.section.stage(p).2);
                if picture || section {
                    s.area.add_tick_callback(|a, _| {
                        a.queue_draw();
                        if STAGE.with_borrow(|s| s.as_ref().is_some_and(|s| s.glide.moving() || s.section.moving())) {
                            glib::ControlFlow::Continue
                        } else {
                            glib::ControlFlow::Break
                        }
                    });
                }
                s.area.queue_draw();
            }
            Preview::Show(on) => {
                s.visible = on;
                if !on {
                    (s.picture, s.glow, s.back) = (None, None, None);
                }
                s.area.queue_draw();
            }
            // Drawn together with the picture that follows.
            Preview::Glow { width, height, bgra } => (s.glow, s.back) = (surface(width, height, bgra), None),
            Preview::Picture { width, height, bgra } => {
                s.picture = surface(width, height, bgra);
                // All of it: WebKit leaves out a strip at the bottom when only a part of the window is drawn again, and the
                // video would cover what lies on it there.
                s.area.queue_draw()
            }
        }
    });
}
fn surface(width: u32, height: u32, bgra: Vec<u8>) -> Option<cairo::ImageSurface> {
    let (w, h) = (width as i32, height as i32);
    cairo::ImageSurface::create_for_data(bgra, cairo::Format::Rgb24, w, h, w * 4).ok()
}
/// Stretches the blurred copy to this many physical pixels.
fn stretch(glow: &cairo::ImageSurface, w: i32, h: i32) -> Result<cairo::ImageSurface, cairo::Error> {
    let to = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h)?;
    let c = cairo::Context::new(&to)?;
    c.scale(w as f64 / glow.width() as f64, h as f64 / glow.height() as f64);
    c.set_source_surface(glow, 0.0, 0.0)?;
    let f = c.source();
    f.set_filter(cairo::Filter::Bilinear);
    f.set_extend(cairo::Extend::Pad);
    c.paint()?;
    Ok(to)
}
/// Keeps everything drawn from now on inside a rectangle with round corners.
fn rounded(c: &cairo::Context, [x, y, right, bottom]: [f64; 4], r: f64) {
    let turn = std::f64::consts::FRAC_PI_2;
    for (i, (cx, cy)) in
        [(right - r, y + r), (right - r, bottom - r), (x + r, bottom - r), (x + r, y + r)].into_iter().enumerate()
    {
        c.arc(cx, cy, r, turn * (i as f64 - 1.0), turn * i as f64);
    }
    c.close_path();
    c.clip();
}
/// `k` is how many physical pixels the desktop counts as one.
fn draw(s: &mut Stage, c: &cairo::Context, k: f64) -> Result<(), cairo::Error> {
    // The window itself is see-through, so this is its black background.
    c.set_source_rgb(0.0, 0.0, 0.0);
    c.paint()?;
    let Some(p) = s.picture.as_ref().filter(|_| s.visible) else { return Ok(()) };
    if let Some(g) = &s.glow {
        // Kept in the size it glides to, and squeezed on the way there.
        let ([l, t, r, b], to) = (s.section.now().map(|v| v as f64), s.section.to());
        let size = (((to[2] - to[0]) as i32).max(1), ((to[3] - to[1]) as i32).max(1));
        if s.back.as_ref().map(|b| (b.width(), b.height())) != Some(size) {
            s.back = Some(stretch(g, size.0, size.1)?);
        }
        c.save()?;
        c.scale(1.0 / k, 1.0 / k);
        rounded(c, [l, t, r, b], s.section.radius as f64);
        c.translate(l, t);
        c.scale((r - l) / size.0 as f64, (b - t) / size.1 as f64);
        c.set_source_surface(s.back.as_ref().unwrap(), 0.0, 0.0)?;
        c.source().set_extend(cairo::Extend::Pad);
        c.paint()?;
        c.restore()?;
    }
    let [x, y, right, bottom] = s.glide.now().map(|v| v as f64 / k);
    let (w, h) = (right - x, bottom - y);
    if w < 1.0 || h < 1.0 {
        return Ok(());
    }
    rounded(c, [x, y, right, bottom], s.glide.radius as f64 / k);
    c.translate(x, y);
    c.scale(w / p.width() as f64, h / p.height() as f64);
    c.set_source_surface(p, 0.0, 0.0)?;
    let f = c.source();
    f.set_filter(cairo::Filter::Bilinear);
    f.set_extend(cairo::Extend::Pad);
    c.paint()
}

/// What a script for the administrator gets: the name, then both ports.
const FIREWALL: &str = include_str!("firewall.sh");
const UFW_RULE: &str = "/etc/ufw/applications.d/iris-phone-camera";
#[derive(Default)]
struct Firewall {
    blocks: bool,
    asked: Option<Instant>,
    busy: bool,
    /** The user said no, so the app stops asking until it starts again. */
    declined: bool,
}
static WALL: Mutex<Firewall> = Mutex::new(Firewall { blocks: false, asked: None, busy: false, declined: false });

/// The answer comes from a moment ago, because asking takes too long for the controller.
pub fn firewall_blocks() -> bool {
    let mut w = WALL.lock().unwrap();
    if !w.busy && w.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
        w.busy = true;
        std::thread::spawn(|| {
            let b = ufw_blocks() || firewalld_blocks();
            let mut w = WALL.lock().unwrap();
            (w.blocks, w.busy, w.asked) = (b, false, Some(Instant::now()));
        });
    }
    w.blocks && !w.declined
}
/// Only an administrator may read ufw's rules. So this looks for the application profile that `firewall.sh` leaves.
fn ufw_blocks() -> bool {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    ufw_drops(&read("/etc/ufw/ufw.conf"), &read("/etc/default/ufw")) && !Path::new(UFW_RULE).exists()
}
fn ufw_drops(conf: &str, defaults: &str) -> bool {
    let value = |text: &str, key: &str| {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
            .last()
            .map(|v| v.trim_matches(['"', '\'', ' ']).to_ascii_uppercase())
    };
    value(conf, "ENABLED").as_deref() == Some("YES")
        && value(defaults, "DEFAULT_INPUT_POLICY").as_deref() != Some("ACCEPT")
}
fn firewalld_blocks() -> bool {
    let ask = |a: &[&str]| Command::new("firewall-cmd").args(a).output().ok();
    let yes = |a: &[&str]| ask(a).is_some_and(|o| o.status.success());
    if !yes(&["--state"]) {
        return false;
    }
    if ask(&["--get-default-zone"]).is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "trusted") {
        return false;
    }
    // Exit code 1 is a clear no. Anything else means that the question was not allowed.
    ask(&[&format!("--query-port={HTTPS_PORT}/tcp")]).is_some_and(|o| o.status.code() == Some(1))
}
/// Asks for the administrator's password, then lets phones in. `false` when the user declines.
pub fn firewall_ask(_window: isize) -> Result<bool> {
    let r = as_admin(FIREWALL, &[APP_NAME, &HTTPS_PORT.to_string(), &CERT_PORT.to_string()]);
    let mut w = WALL.lock().unwrap();
    match r? {
        Some(0) => {
            (w.blocks, w.asked) = (false, None);
            Ok(true)
        }
        Some(c) => bail!("The firewall did not accept the rule (code {c})."),
        None => {
            w.declined = true;
            Ok(false)
        }
    }
}

/// What starts this app again. An AppImage runs from a folder that is gone afterwards.
fn program() -> Result<PathBuf> {
    Ok(match std::env::var_os("APPIMAGE") {
        Some(p) => p.into(),
        None => std::env::current_exe()?,
    })
}
fn autostart_of(id: &str) -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("autostart").join(format!("{id}.desktop")))
}
fn autostart() -> Option<PathBuf> {
    autostart_of(crate::ID)
}
/// The entry is named after the app's ID. Under the old name it would start the app, but could not be turned off.
pub fn keep_autostart() {
    if let (Some(old), Some(new)) = (autostart_of(crate::OLD_ID), autostart()) {
        if !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
}
fn entry(program: &str, args: &str) -> String {
    let mut quoted = String::new();
    for c in program.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push_str("\\\\");
                quoted.push(c)
            }
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName={APP_NAME}\nExec=\"{quoted}\"{args}\nX-GNOME-Autostart-enabled=true\n"
    )
}
pub fn starts_at_sign_in() -> bool {
    let entry_is_ours = || {
        let (now, program) = (std::fs::read_to_string(autostart()?).ok()?, program().ok()?);
        // Older versions wrote the entry without the argument.
        Some([&format!(" {QUIET}"), ""].into_iter().any(|a| now == entry(program.to_str().unwrap_or_default(), a)))
    };
    entry_is_ours().unwrap_or(false)
}
pub fn start_at_sign_in(on: bool) -> Result<()> {
    let f = autostart().context("there is no home folder")?;
    if !on {
        return match std::fs::remove_file(f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(f.parent().unwrap())?;
    let program = program()?;
    let program = program.to_str().context("the program's folder has an unusual name")?;
    Ok(std::fs::write(f, entry(program, &format!(" {QUIET}")))?)
}

/// Not every desktop has a tray, and some get one only with an extension.
fn tray_host() -> bool {
    let ask = || -> Option<bool> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let name = "org.kde.StatusNotifierWatcher";
        let answer = bus.call_sync(
            Some(name),
            "/StatusNotifierWatcher",
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(name, "IsStatusNotifierHostRegistered").to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            1000,
            gio::Cancellable::NONE,
        );
        answer.ok()?.child_value(0).as_variant()?.get()
    };
    ask().unwrap_or(false)
}
/// One miss doesn't count, because a panel that starts again is gone for a moment.
fn tray_now(there: bool, before: Option<bool>, misses: &mut u32) -> bool {
    *misses = if there { 0 } else { *misses + 1 };
    there || (before == Some(true) && *misses < 3)
}
/// Tells at once and after every change whether the desktop shows tray icons, until `tell` returns false.
pub fn watch_tray(tell: impl Fn(bool) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let (mut told, mut misses) = (None, 0);
        loop {
            let now = tray_now(tray_host(), told, &mut misses);
            if told != Some(now) {
                told = Some(now);
                if !tell(now) {
                    return;
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// The user's own Videos folder, in whatever language it is named.
pub fn videos() -> Option<PathBuf> {
    dirs::video_dir().or_else(|| Some(dirs::home_dir()?.join("Videos")))
}
/// The time in a form that sorts and is allowed in file names.
pub fn stamp() -> String {
    glib::DateTime::now_local()
        .and_then(|t| t.format("%Y-%m-%d %H.%M.%S"))
        .map_or_else(|_| iris_core::unix_now().to_string(), Into::into)
}

/// The desktop's own folder window. Nothing when the user cancels. Not for the interface thread, which has to show it.
pub fn pick_folder(_window: isize, now: &Path) -> Result<Option<PathBuf>> {
    let ((tx, rx), now) = (mpsc::channel(), now.to_owned());
    glib::MainContext::default().invoke(move || {
        let parent = STAGE.with_borrow(|s| s.as_ref().and_then(|s| s.area.toplevel()?.downcast::<gtk::Window>().ok()));
        let d = gtk::FileChooserNative::new(None, parent.as_ref(), gtk::FileChooserAction::SelectFolder, None, None);
        d.set_modal(true);
        d.set_current_folder(now);
        // Nobody else holds the window, so it holds itself until it has an answer.
        let keep = Rc::new(RefCell::new(Some(d.clone())));
        d.connect_response(move |d, r| {
            let _ = tx.send(if r == gtk::ResponseType::Accept { d.filename() } else { None });
            d.hide();
            let k = keep.take();
            glib::idle_add_local_once(move || drop(k));
        });
        d.show();
    });
    Ok(rx.recv().unwrap_or(None))
}
/// Opens the folder with this file selected, or just the folder where the file manager can't do that.
pub fn show_file(file: &Path) {
    let file = file.to_owned();
    std::thread::spawn(move || {
        let ask = || -> Result<(), glib::Error> {
            let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
            let what = (vec![gio::File::for_path(&file).uri().to_string()], "").to_variant();
            bus.call_sync(
                Some("org.freedesktop.FileManager1"),
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1",
                "ShowItems",
                Some(&what),
                None,
                gio::DBusCallFlags::NONE,
                5000,
                gio::Cancellable::NONE,
            )
            .map(|_| ())
        };
        if ask().is_err() {
            if let Some(d) = file.parent() {
                open(&d.to_string_lossy());
            }
        }
    });
}
/// Only called with addresses and folders fixed in this program.
pub fn open(what: &str) {
    let uri = if what.starts_with('/') { gio::File::for_path(what).uri().to_string() } else { what.to_string() };
    std::thread::spawn(move || {
        if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE) {
            log::error!("can't open {uri}: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ufw_blocks_only_when_it_is_on_and_drops() {
        let (on, drop) = ("# comment\nENABLED=yes\nLOGLEVEL=low\n", "DEFAULT_INPUT_POLICY=\"DROP\"\n");
        assert!(ufw_drops(on, drop) && ufw_drops(on, "DEFAULT_INPUT_POLICY=\"REJECT\""));
        assert!(
            !ufw_drops("ENABLED=no", drop) && !ufw_drops("", "") && !ufw_drops(on, "DEFAULT_INPUT_POLICY=\"ACCEPT\"")
        );
    }
    #[test]
    fn the_start_entry_survives_unusual_folders() {
        assert!(entry("/opt/My Apps/iris", " --background").contains("\nExec=\"/opt/My Apps/iris\" --background\n"));
        assert!(entry("/a$b/100%", "").contains("\nExec=\"/a\\\\$b/100%%\"\n"));
    }
    #[test]
    fn a_panel_may_start_again_but_not_stay_away() {
        let mut misses = 0;
        assert!(!tray_now(false, None, &mut misses));
        assert!(tray_now(true, Some(false), &mut misses));
        let seen = [false, false, true, false, false, false].map(|t| tray_now(t, Some(true), &mut misses));
        assert_eq!(seen, [true, true, true, true, true, false]);
    }
    #[test]
    fn the_time_can_be_a_file_name() {
        let s = stamp();
        assert!(s.len() == 19 && !s.contains(['/', ':']), "{s}");
    }
}
