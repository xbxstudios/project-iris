#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop app: one window, one controller, and the commands the interface may call.
mod capture;
mod control;
mod log_file;
mod store;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod system;
mod tray;
#[cfg(test)]
mod types;
mod updater;

use control::{Command, Control, UiState};
use iris_core::APP_NAME;
use iris_media::{Engine, Look, Place};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{ipc::Response, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::mpsc::UnboundedSender;

struct Desk {
    tx: UnboundedSender<control::Input>,
    engine: Arc<Engine>,
    latest: Arc<Mutex<UiState>>,
    store: store::Store,
}
/// Written into the entry that starts the app when the user signs in.
pub const QUIET: &str = "--background";
/// The updater starts the new version with the old one's arguments and adds this one, because the user was looking.
pub const VISIBLE: &str = "--open";
fn quiet(args: impl IntoIterator<Item = String>) -> bool {
    let args: Vec<_> = args.into_iter().collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    has(QUIET) && !has(VISIBLE)
}
type Res<T = ()> = Result<T, String>;
fn text(e: anyhow::Error) -> String {
    let e = format!("{e:#}");
    log::error!("the interface asked for something: {e}");
    e
}

#[tauri::command]
fn state(d: State<Desk>) -> UiState {
    d.latest.lock().unwrap().clone()
}
#[tauri::command]
fn command(d: State<Desk>, c: Command) {
    let _ = d.tx.send(control::Input::Ui(c));
}
/// Panel, preset and picture choices belong to the interface. The app only keeps them.
#[tauri::command]
fn prefs(d: State<Desk>) -> serde_json::Value {
    d.store.load("interface.json").unwrap_or_default()
}
#[tauri::command(async)]
fn save_prefs(d: State<Desk>, prefs: serde_json::Value) -> Res {
    d.store.save("interface.json", &prefs).map_err(text)
}
#[tauri::command(async)]
fn look(d: State<Desk>, look: Look) -> Res {
    d.engine.set_look(look).map_err(text)?;
    let _ = d.tx.send(control::Input::Look);
    Ok(())
}
#[tauri::command(async)]
fn place(d: State<Desk>, place: Place) -> Res {
    d.engine.place(place).map_err(text)
}
/// Two little-endian sizes, then RGBA rows. Empty while there is no picture.
#[tauri::command(async)]
fn thumb(d: State<Desk>) -> Result<Response, String> {
    Ok(Response::new(match d.engine.thumb().map_err(text)? {
        Some(t) => [&t.width.to_le_bytes()[..], &t.height.to_le_bytes()[..], &t.rgba].concat(),
        None => vec![],
    }))
}

const ID: &str = "wtf.xbx.iris";
/// The app's ID until December 2026. Phones, certificates and settings of such a copy are in a folder with this name.
const OLD_ID: &str = "dev.iris.desktop";

/// Known before Tauri starts, so the log can begin first. The same folder as Tauri's `app_local_data_dir`.
fn data_dir(identifier: &str) -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("IRIS_DATA") {
        return Some(d.into());
    }
    let all = dirs::data_local_dir()?;
    // The copy that tests the updater has an ID of its own and must leave the real app's folder alone.
    if identifier != ID {
        return Some(all.join(identifier));
    }
    #[cfg(target_os = "linux")]
    system::keep_autostart();
    Some(keep_data(&all.join(OLD_ID), all.join(ID)))
}
/// Moves the old folder to the new name. Windows refuses while something in it is open, for example right after an
/// update. Then the old one stays in use until the next start, so that no paired phone is lost.
fn keep_data(old: &Path, new: PathBuf) -> PathBuf {
    if new.exists() || !old.exists() {
        return new;
    }
    match std::fs::rename(old, &new) {
        Ok(()) => new,
        Err(_) => old.into(),
    }
}

/// Steps that need admin rights run as a second, short-lived copy of this program.
#[cfg(windows)]
fn admin_step() {
    let step = std::env::args().nth(1);
    if let Some(r) = match step.as_deref() {
        Some("--webcam-install") => Some(iris_media::webcam::setup(true, APP_NAME)),
        Some("--webcam-remove") => Some(iris_media::webcam::setup(false, APP_NAME)),
        Some("--firewall-allow") => Some(system::firewall_allow()),
        // The uninstaller asks for admin rights once, for everything the app ever used them for.
        Some("--uninstall") => Some(system::firewall_forget().and(iris_media::webcam::setup(false, APP_NAME))),
        _ => None,
    } {
        let code = r.map_or_else(
            |e| e.root_cause().downcast_ref::<std::io::Error>().and_then(|e| e.raw_os_error()).unwrap_or(1),
            |_| 0,
        );
        std::process::exit(code);
    }
}

fn main() {
    #[cfg(windows)]
    admin_step();
    let context = tauri::generate_context!();
    let data = data_dir(&context.config().identifier);
    if let Some(d) = &data {
        log_file::start(d);
    }
    iris_media::init().expect(if cfg!(windows) {
        "Windows media components are missing"
    } else {
        "GStreamer is missing"
    });
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut b = tauri::Builder::default().plugin(tauri_plugin_updater::Builder::new().build());
    // A separate data folder means a test run, which may sit beside the real app.
    if std::env::var_os("IRIS_DATA").is_none() {
        b = b.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(d) = app.try_state::<Desk>().filter(|_| !quiet(args)) {
                let _ = d.tx.send(control::Input::Open);
            }
        }));
    }
    b.invoke_handler(tauri::generate_handler![state, command, prefs, save_prefs, look, place, thumb])
        .setup(|app| {
            // Not earlier: a second start only shows the window of the first and ends.
            let version = &app.package_info().version;
            log::info!("{APP_NAME} {version} started on {}", system::version());
            let test = std::env::var_os("IRIS_DATA");
            let data = data.ok_or("there is no folder for the app's data")?;
            let store = store::Store::open(data.clone())?;
            let mut w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(APP_NAME)
                .inner_size(1180.0, 760.0)
                .min_inner_size(640.0, 460.0)
                .decorations(false)
                .shadow(true)
                .transparent(true)
                .visible(false)
                .focused(test.is_none());
            // Named even where it is Tauri's own choice, because the data can still be in the old folder.
            w = w.data_directory(if test.is_some() { data.join("webview") } else { data });
            if let Ok(a) = std::env::var("IRIS_WEBVIEW_ARGS") {
                if test.is_some() {
                    w = w.additional_browser_args(&a);
                }
            }
            let w = w.build()?;
            let engine = Arc::new(system::engine(&w)?);
            let latest = Arc::new(Mutex::new(UiState::default()));
            let tx = Control::start(
                app.handle().clone(),
                store.clone(),
                engine.clone(),
                latest.clone(),
                quiet(std::env::args()),
            )?;
            app.manage(Desk { tx, engine, latest, store });
            Ok(())
        })
        // Shown once the page has drawn, so the window never flashes empty.
        .on_page_load(|w, p| {
            if p.event() == tauri::webview::PageLoadEvent::Finished {
                match w.try_state::<Desk>() {
                    Some(d) => drop(d.tx.send(control::Input::Drawn)),
                    None => drop(w.window().show()),
                }
            }
        })
        // Closing hides the window or quits. A recording is finished first.
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if let Some(d) = w.try_state::<Desk>() {
                    if d.tx.send(control::Input::Close).is_ok() {
                        api.prevent_close();
                    }
                }
            }
        })
        .build(context)
        .expect("the app could not start")
        .run(|_, e| {
            // Without this line before the next start, the app crashed or was ended from outside.
            if let tauri::RunEvent::Exit = e {
                log::info!("{APP_NAME} closed");
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_start_by_the_system_is_quiet() {
        let q = |a: &[&str]| quiet(a.iter().map(|a| a.to_string()));
        assert!(q(&["iris", QUIET]));
        assert!(!q(&["iris"]) && !q(&["iris", QUIET, VISIBLE]));
    }

    #[test]
    fn data_moves_to_the_new_id_once() {
        let all = std::env::temp_dir().join(format!("iris-id-{}", std::process::id()));
        let (old, new) = (all.join(OLD_ID), all.join(ID));
        // A fresh install has nothing to move.
        assert_eq!(keep_data(&old, new.clone()), new);
        assert!(!new.exists());

        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("phones.json"), "paired").unwrap();
        assert_eq!(keep_data(&old, new.clone()), new);
        assert!(!old.exists());

        // What is in the new folder is never replaced.
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("phones.json"), "older").unwrap();
        assert_eq!(keep_data(&old, new.clone()), new);
        assert_eq!(std::fs::read_to_string(new.join("phones.json")).unwrap(), "paired");
        std::fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn the_id_is_the_configured_one() {
        let c: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(c["identifier"], ID);
    }
}
