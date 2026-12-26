//! The app's side of the virtual webcam: turns the finished picture into a 1080p NV12 frame and keeps the camera registered.
use anyhow::{anyhow, bail, Context, Result};
use iris_camera::{link::Link, CLSID_TEXT};
use serde::Serialize;
use std::{os::windows::ffi::OsStrExt, path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::{core::{w, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::*, Media::MediaFoundation::*, System::{Com::*, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}}};

/// Shared memory exists only after an app opened the camera, so the engine keeps asking for it.
#[derive(Default)]
pub(crate) struct Feed { link: Option<Link>, tried: Option<Instant>, pub live: bool }
impl Feed {
    /// The place to write to, but only while somebody is watching.
    pub fn wanted(&mut self) -> Option<&Link> {
        if self.link.is_none() && self.tried.is_none_or(|t| t.elapsed() > Duration::from_millis(200)) {
            self.tried = Some(Instant::now());
            self.link = Link::attach().ok();
        }
        self.link.as_ref().filter(|l| l.wanted())
    }
    /// Called regularly, so a short gap in the video does not flash the placeholder.
    pub fn hold(&mut self) { if self.live { if let Some(l) = self.wanted() { l.hold(); } } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Installed { No, Outdated, Yes }

const KEY: &str = "Software\\Classes\\CLSID\\";
fn wide(p: &Path) -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() }
/// The DLL that belongs to this build, beside the program.
fn bundled() -> Result<PathBuf> {
    let beside = std::env::current_exe()?.with_file_name("iris_camera.dll");
    // Cargo leaves a dependency's DLL in "deps" and only a finished package has it beside the app.
    let deps = beside.with_file_name("deps").join("iris_camera.dll");
    Ok(if !beside.exists() && deps.exists() { deps } else { beside })
}

fn registered() -> Option<PathBuf> {
    let key = HSTRING::from(format!("{KEY}{CLSID_TEXT}\\InprocServer32"));
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    let s = String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]);
    Some(s.into())
}
pub fn installed() -> Installed {
    let Some(old) = registered().and_then(|p| std::fs::read(p).ok()) else { return Installed::No };
    match bundled().and_then(|p| Ok(std::fs::read(p)?)) { Ok(new) if new != old => Installed::Outdated, _ => Installed::Yes }
}

fn camera(name: &str) -> Result<IMFVirtualCamera> {
    // Stays listed while the app is closed and shows the placeholder then, so other apps keep it selected.
    unsafe { Ok(MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, MFVirtualCameraLifetime_System, MFVirtualCameraAccess_CurrentUser, &HSTRING::from(name), &HSTRING::from(CLSID_TEXT), None)?) }
}
/// Media Foundation wants a COM thread, and the interface thread must not wait for it.
fn on_com_thread<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; let r = f(); CoUninitialize(); r }).join().map_err(|_| anyhow!("the camera service did not answer"))?
}
/// Makes the camera appear in other apps. Needs no admin rights once the DLL is installed. Safe to repeat.
pub fn start(name: &str) -> Result<()> { let n = name.to_owned(); on_com_thread(move || unsafe { Ok(camera(&n)?.Start(None)?) }) }
pub fn remove(name: &str) -> Result<()> { let n = name.to_owned(); on_com_thread(move || unsafe { Ok(camera(&n)?.Remove()?) }) }

/// Runs this program again with admin rights for the one step that needs them. `false` when the user declines.
pub fn elevate(install: bool, window: isize) -> Result<bool> {
    let exe = wide(&std::env::current_exe()?);
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, hwnd: HWND(window as _), lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: if install { w!("--webcam-install") } else { w!("--webcam-remove") }, nShow: SW_HIDE.0, ..Default::default()
    };
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut i) { return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(false) } else { Err(e.into()) } }
        let mut code = 1;
        let done = WaitForSingleObject(i.hProcess, 60_000) == WAIT_OBJECT_0 && GetExitCodeProcess(i.hProcess, &mut code).is_ok();
        let _ = CloseHandle(i.hProcess);
        if !done || code != 0 { bail!("Windows could not finish the webcam setup (code {code})") }
        Ok(true)
    }
}

/// The admin half. Program Files is used because the camera service loads the DLL, and normal programs must not be able to replace it.
pub fn setup(install: bool, folder: &str) -> Result<()> {
    unsafe {
        // Asked from Windows, not from environment variables, which other programs can set.
        let known = |id| -> Result<PathBuf> { let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?; let s = p.to_string()?; CoTaskMemFree(Some(p.0 as _)); Ok(s.into()) };
        let dir = known(&FOLDERID_ProgramFiles)?.join(folder);
        let (dll, key) = (dir.join("iris_camera.dll"), HSTRING::from(format!("{KEY}{CLSID_TEXT}")));
        // The camera service keeps the DLL open. Windows starts it again by itself.
        let sc = known(&FOLDERID_System)?.join("sc.exe");
        for s in ["FrameServerMonitor", "FrameServer"] { let _ = std::process::Command::new(&sc).args(["stop", s]).output(); }
        for n in 0.. {
            match std::fs::remove_file(&dll) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) if n == 30 => return Err(e).context("the old webcam file is still in use"),
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
        if !install {
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &key);
            let _ = std::fs::remove_dir(&dir); // only when empty
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        std::fs::copy(bundled()?, &dll).context("the webcam file is missing beside the program")?;
        let sub = HSTRING::from(format!("{KEY}{CLSID_TEXT}\\InprocServer32"));
        let path = wide(&dll);
        RegSetKeyValueW(HKEY_LOCAL_MACHINE, &sub, PCWSTR::null(), REG_SZ.0, Some(path.as_ptr() as _), path.len() as u32 * 2).ok()?;
        RegSetKeyValueW(HKEY_LOCAL_MACHINE, &sub, w!("ThreadingModel"), REG_SZ.0, Some(w!("Both").as_ptr() as _), 10).ok()?;
        Ok(())
    }
}
