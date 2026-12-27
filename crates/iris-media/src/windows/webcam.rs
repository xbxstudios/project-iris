//! The app's side of the virtual webcam: turns the finished picture into a 1080p NV12 frame and keeps the camera registered.
//! Windows learns of the camera in one of two ways, never both: its own virtual cameras, or the driver in `driver.rs`.
//! Either way it loads the same `iris_camera.dll`.
use crate::driver;
use anyhow::{anyhow, bail, Context, Result};
use iris_camera::{link::Link, name::camera, BUILD, CLSID_TEXT};
use serde::Serialize;
use std::{
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Media::MediaFoundation::*,
        Security::{Authorization::ConvertSidToStringSidW, *},
        Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT},
        System::{Com::*, Registry::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
    },
};

/// Shared memory exists only after an app opened the camera, so the engine keeps asking for it.
#[derive(Default)]
pub(crate) struct Feed {
    link: Option<Link>,
    tried: Option<Instant>,
    pub live: bool,
}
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
    pub fn hold(&mut self) {
        if self.live {
            if let Some(l) = self.wanted() {
                l.hold();
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Installed {
    No,
    Outdated,
    Yes,
}

const KEY: &str = "Software\\Classes\\CLSID\\";
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
/// A DLL that belongs to this build, beside the program.
pub(crate) fn bundled(dll: &str) -> Result<PathBuf> {
    let beside = std::env::current_exe()?.with_file_name(dll);
    // Cargo leaves a dependency's DLL in "deps" and only a finished package has it beside the app. Examples lie one folder deeper.
    let deps = beside.ancestors().skip(1).take(2).map(|d| d.join("deps").join(dll)).find(|p| p.exists());
    Ok(if beside.exists() { beside } else { deps.unwrap_or(beside) })
}

fn registry(key: &str, value: PCWSTR) -> Option<String> {
    let key = HSTRING::from(key);
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, &key, value, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n))
    }
    .ok()
    .ok()?;
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
pub fn installed() -> Installed {
    let key = format!("{KEY}{CLSID_TEXT}");
    if !registry(&format!("{key}\\InprocServer32"), PCWSTR::null()).is_some_and(|p| Path::new(&p).exists()) {
        return Installed::No;
    }
    let current = registry(&key, w!("Build")).as_deref() == Some(BUILD)
        && (!has_driver() || registry(&key, w!("DriverBuild")).as_deref() == Some(iris_driver::BUILD));
    if current {
        Installed::Yes
    } else {
        Installed::Outdated
    }
}
/// Why the last attempt to install the driver failed. The admin half leaves it in a file, because it can't write the log.
pub fn driver_problem(name: &str) -> Option<String> {
    driver::problem(&known(&FOLDERID_ProgramFiles).ok()?.join(name))
}
/// Whether the camera comes from Iris' own driver, instead of Windows' virtual cameras.
pub fn has_driver() -> bool {
    driver::installed()
}

/// Media Foundation wants a COM thread, and the interface thread must not wait for it.
fn on_com_thread<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, 0)?;
        let r = f();
        let _ = MFShutdown();
        CoUninitialize();
        r
    })
    .join()
    .map_err(|_| anyhow!("the camera service did not answer"))?
}
/// The camera's name as other apps see it, or nothing when it is not listed.
pub fn listed(name: &str) -> Result<Option<String>> {
    let n = name.to_owned();
    on_com_thread(move || unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 1)?;
        let a = a.unwrap();
        a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut list, mut len, mut found) = (std::ptr::null_mut(), 0, None);
        MFEnumDeviceSources(&a, &mut list, &mut len)?;
        for d in (0..len as usize).filter_map(|i| (*list.add(i)).take()) {
            let (mut s, mut l) = (PWSTR::null(), 0);
            if d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut l).is_err() {
                continue;
            }
            let seen = s.to_string().unwrap_or_default();
            CoTaskMemFree(Some(s.0 as _));
            if seen == n || seen.starts_with(&format!("{n} (")) {
                found = Some(seen)
            }
        }
        CoTaskMemFree(Some(list as _));
        Ok(found)
    })
}
fn task(name: &str) -> String {
    format!("{name} webcam name")
}
fn system(program: &str) -> Result<std::process::Command> {
    use std::os::windows::process::CommandExt;
    // Asked from Windows, not from environment variables, which other programs can set.
    let mut c = std::process::Command::new(known(&FOLDERID_System)?.join(program));
    c.creation_flags(CREATE_NO_WINDOW.0);
    Ok(c)
}
pub(crate) fn known(id: &windows::core::GUID) -> Result<PathBuf> {
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string()?;
        CoTaskMemFree(Some(p.0 as _));
        Ok(s.into())
    }
}

/// Makes sure the camera is listed, with its own name if Windows allows it, and says how other apps see it.
/// Needs no admin rights once `setup` ran. Leaves a camera that is fine alone, because recreating it interrupts its users.
pub fn ensure(name: &str) -> Result<String> {
    let now = listed(name)?;
    if now.as_deref() == Some(name) {
        return Ok(name.into());
    }
    // The driver's camera can't be started from here. A second one beside it would only confuse.
    if has_driver() {
        return appears(name, Duration::from_secs(5))
            .then(|| name.into())
            .context("The driver is installed, but Windows does not list its camera.");
    }
    if system("schtasks.exe")?.args(["/run", "/tn", &task(name)]).output().is_ok_and(|o| o.status.success()) {
        if appears(name, Duration::from_secs(5)) {
            return Ok(name.into());
        }
    }
    if let Some(n) = listed(name)? {
        return Ok(n);
    }
    start(name)?;
    listed(name)?.context("Windows did not list the webcam")
}
/// Waits until the camera is listed under exactly this name.
fn appears(name: &str, within: Duration) -> bool {
    let from = Instant::now();
    loop {
        if listed(name).is_ok_and(|n| n.as_deref() == Some(name)) {
            return true;
        }
        if from.elapsed() > within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// Makes the camera appear without the task, under the name Windows gives it.
pub fn start(name: &str) -> Result<()> {
    let n = name.to_owned();
    on_com_thread(move || unsafe { Ok(camera(&n)?.Start(None)?) })
}
pub fn remove(name: &str) -> Result<()> {
    let n = name.to_owned();
    on_com_thread(move || unsafe { Ok(camera(&n)?.Remove()?) })
}

/// Runs this program again with admin rights for one step. `false` when the user declines.
pub fn elevate(step: &str, window: isize) -> Result<bool> {
    let (exe, step) = (wide(&std::env::current_exe()?), HSTRING::from(step));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: HWND(window as _),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(step.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut i) {
            return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(false) } else { Err(e.into()) };
        }
        let mut code = 1;
        let done = WaitForSingleObject(i.hProcess, 180_000) == WAIT_OBJECT_0
            && GetExitCodeProcess(i.hProcess, &mut code).is_ok();
        let _ = CloseHandle(i.hProcess);
        if !done || code != 0 {
            bail!("Windows could not finish this step (code {code}).")
        }
        Ok(true)
    }
}

/// A DLL that a program still has open can't be deleted, but it can be moved aside. Windows deletes it at the next start.
fn discard(dll: &Path) -> Result<()> {
    match std::fs::remove_file(dll) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => {}
    }
    let aside = (0..).map(|n| dll.with_extension(format!("{n}.old"))).find(|p| !p.exists()).unwrap();
    std::fs::rename(dll, &aside).context("the old webcam file is still in use")?;
    let _ = unsafe { MoveFileExW(PCWSTR(wide(&aside).as_ptr()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    /** Windows' own virtual camera. */
    Windows,
    /** Iris' own driver, or Windows' camera if that fails. */
    Driver,
    Remove,
}

/// The admin half. Program Files is used because the camera service loads the DLL, and normal programs must not be able to replace it.
pub fn setup(to: Setup, name: &str) -> Result<()> {
    let dir = known(&FOLDERID_ProgramFiles)?.join(name);
    let (dll, xml, key) =
        (dir.join("iris_camera.dll"), dir.join("task.xml"), HSTRING::from(format!("{KEY}{CLSID_TEXT}")));
    // The camera goes while its DLL still exists. After that nothing is left to undo.
    let _ = remove(name);
    driver::remove(&dir)?;
    for s in ["FrameServerMonitor", "FrameServer"] {
        let _ = system("sc.exe")?.args(["stop", s]).output();
    }
    for f in std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "old"))
    {
        let _ = std::fs::remove_file(f.path());
    }
    discard(&dll)?;
    unsafe {
        let _ = system("schtasks.exe")?.args(["/delete", "/f", "/tn", &task(name)]).output();
        driver::forget_problem(&dir);
        if to == Setup::Remove {
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &key);
            let _ = std::fs::remove_file(&xml);
            let _ = std::fs::remove_dir(&dir); // only when empty
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        std::fs::copy(bundled("iris_camera.dll")?, &dll).context("the webcam file is missing beside the program")?;
        let sub = HSTRING::from(format!("{KEY}{CLSID_TEXT}\\InprocServer32"));
        let path = wide(&dll);
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            &sub,
            PCWSTR::null(),
            REG_SZ.0,
            Some(path.as_ptr() as _),
            path.len() as u32 * 2,
        )
        .ok()?;
        RegSetKeyValueW(HKEY_LOCAL_MACHINE, &sub, w!("ThreadingModel"), REG_SZ.0, Some(w!("Both").as_ptr() as _), 10)
            .ok()?;
        for (value, build) in [(w!("Build"), BUILD), (w!("DriverBuild"), iris_driver::BUILD)] {
            let build = wide(Path::new(build));
            RegSetKeyValueW(
                HKEY_LOCAL_MACHINE,
                &key,
                value,
                REG_SZ.0,
                Some(build.as_ptr() as _),
                build.len() as u32 * 2,
            )
            .ok()?;
        }
    }
    let mut failed = None;
    if to == Setup::Driver {
        let r = driver::install(&dir, name, CLSID_TEXT).and_then(|()| {
            if appears(name, Duration::from_secs(15)) {
                Ok(())
            } else {
                bail!("Windows took the driver, but does not list its camera")
            }
        });
        let Err(e) = r else { return Ok(()) };
        driver::write_problem(&dir, &format!("{e:#}"));
        // Should this fail too, both cameras would be listed. Better to stop and say so.
        driver::remove(&dir)?;
        failed = Some(e);
    }
    // Without the task the webcam still works, only under the longer name.
    let text = task_xml(&user()?, &known(&FOLDERID_System)?.join("rundll32.exe"), &dll, name);
    std::fs::write(
        &xml,
        [0xFEFF].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<_>>(),
    )?;
    let _ = system("schtasks.exe")?.args(["/create", "/f", "/tn", &task(name), "/xml"]).arg(&xml).output();
    let n = name.to_owned();
    let _ = on_com_thread(move || Ok(iris_camera::name::restore(&n)?));
    failed.map_or(Ok(()), Err)
}
/// The account this runs as, in the form the task needs.
fn user() -> Result<String> {
    unsafe {
        let (mut t, mut n) = (HANDLE::default(), 0);
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        let _ = GetTokenInformation(t, TokenUser, None, 0, &mut n);
        let mut b = vec![0u64; n as usize / 8 + 1];
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), n, &mut n);
        let _ = CloseHandle(t);
        r?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
        let text = s.to_string()?;
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        Ok(text)
    }
}
/// Everything the task runs lies in folders only an administrator can change, so it can't be used to gain rights.
fn task_xml(user: &str, rundll: &Path, dll: &Path, name: &str) -> String {
    let safe = |s: String| s.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Gives the {n} webcam its plain name after Windows starts.</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT1M</ExecutionTimeLimit><Hidden>true</Hidden></Settings>
<Actions Context="Author"><Exec><Command>{r}</Command><Arguments>"{d}",RestoreCameraName {n}</Arguments></Exec></Actions>
</Task>"#,
        n = safe(name.into()),
        r = safe(rundll.display().to_string()),
        d = safe(dll.display().to_string())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dll_in_use_is_moved_aside() {
        let d = std::env::temp_dir().join(format!("iris-dll-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("iris_camera.dll");
        std::fs::copy(std::env::current_exe().unwrap(), &f).unwrap();
        // A running program is locked the same way as a loaded DLL.
        let mut run =
            std::process::Command::new(&f).arg("--list").stdout(std::process::Stdio::piped()).spawn().unwrap();
        discard(&f).unwrap();
        assert!(!f.exists());
        discard(&f).unwrap();
        let _ = run.wait();
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn the_task_runs_only_protected_files() {
        let x = task_xml(
            &user().unwrap(),
            &known(&FOLDERID_System).unwrap().join("rundll32.exe"),
            Path::new(r"C:\Program Files\A&B\iris_camera.dll"),
            "A&B",
        );
        assert!(
            x.contains("<UserId>S-1-5-")
                && x.contains(r#""C:\Program Files\A&amp;B\iris_camera.dll",RestoreCameraName A&amp;B<"#)
                && x.to_lowercase().contains(r"\system32\rundll32.exe</command>")
        );
    }
}
