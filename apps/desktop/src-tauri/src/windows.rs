//! Small conversations with Windows: the firewall, starting at sign-in and opening links.
use anyhow::{bail, Result};
use iris_core::APP_NAME;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{
            Com::*,
            Registry::*,
            SystemInformation::{GetLocalTime, GetSystemDirectoryW},
        },
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

const RULES: PCWSTR =
    w!("SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\FirewallRules");
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// This home network, and Tailscale's own range.
const FROM: &str = "remoteip=localsubnet,100.64.0.0/10";

/// How messages name the system.
pub const NAME: &str = "Windows";
/// For the log. The registry has the real build, while Windows tells programs an older one.
pub fn version() -> String {
    let (mut b, mut n) = ([0u16; 32], 64u32);
    let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let r = unsafe {
        let to = Some(b.as_mut_ptr() as _);
        RegGetValueW(HKEY_LOCAL_MACHINE, key, w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, to, Some(&mut n))
    };
    let build = if r.is_ok() { String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]) } else { "?".into() };
    format!("Windows, build {build}")
}

pub fn handle(w: &tauri::WebviewWindow) -> isize {
    w.hwnd().map_or(0, |h| h.0 as isize)
}
/// The engine draws right into the window, under the interface.
pub fn engine(w: &tauri::WebviewWindow) -> Result<iris_media::Engine> {
    iris_media::Engine::new(Some(w.hwnd()?.0 as isize))
}

/// Windows adds blocking rules without a word when its network question is dismissed. No phone can connect then.
fn blocks(rule: &str, exe: &Path) -> bool {
    let has = |k: &str, v: &str| {
        rule.split('|')
            .any(|p| p.split_once('=').is_some_and(|(a, b)| a.eq_ignore_ascii_case(k) && b.eq_ignore_ascii_case(v)))
    };
    has("Action", "Block") && has("Active", "TRUE") && has("Dir", "In") && has("App", &exe.to_string_lossy())
}
pub fn firewall_blocks() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, RULES, None, KEY_READ, &mut key).is_err() {
            return false;
        }
        let (mut name, mut data, mut hit) = ([0u16; 512], vec![0u8; 16 << 10], false);
        for i in 0.. {
            let (mut n, mut d) = (name.len() as u32, data.len() as u32);
            let r = RegEnumValueW(
                key,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &mut n,
                None,
                None,
                Some(data.as_mut_ptr()),
                Some(&mut d),
            );
            if r == ERROR_MORE_DATA {
                continue;
            }
            if r.is_err() {
                break;
            }
            let text: Vec<u16> = data[..d as usize]
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .take_while(|c| *c != 0)
                .collect();
            if blocks(&String::from_utf16_lossy(&text), &exe) {
                hit = true;
                break;
            }
        }
        let _ = RegCloseKey(key);
        hit
    }
}
fn program() -> Result<String> {
    Ok(format!("program={}", std::env::current_exe()?.display()))
}
fn netsh(a: &[&str]) -> Result<std::process::Output> {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    let netsh = PathBuf::from(String::from_utf16_lossy(&b[..n])).join("netsh.exe");
    Ok(Command::new(netsh).args(["advfirewall", "firewall"]).args(a).creation_flags(0x0800_0000).output()?)
}
/// Asks for admin rights, then lets phones in. `false` when the user declines.
pub fn firewall_ask(window: isize) -> Result<bool> {
    iris_media::webcam::elevate("--firewall-allow", window)
}
/// Needs admin rights. Removes every incoming rule of this program. Having none is fine.
pub fn firewall_forget() -> Result<()> {
    netsh(&["delete", "rule", "name=all", "dir=in", &program()?]).map(|_| ())
}
/// Needs admin rights. Replaces every incoming rule of this program with one that lets in nearby devices and Tailscale only.
pub fn firewall_allow() -> Result<()> {
    firewall_forget()?;
    if !netsh(&[
        "add",
        "rule",
        &format!("name={APP_NAME}"),
        "dir=in",
        "action=allow",
        "profile=any",
        FROM,
        &program()?,
    ])?
    .status
    .success()
    {
        bail!("Windows Firewall did not accept the rule")
    }
    if firewall_blocks() {
        bail!("Windows Firewall still blocks this app")
    }
    Ok(())
}

pub fn starts_at_sign_in() -> bool {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let name = HSTRING::from(APP_NAME);
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, &name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n))
    }
    .is_ok();
    ok && std::env::current_exe()
        .is_ok_and(|e| starts(&String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]), &e))
}
fn run_entry(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), crate::QUIET)
}
/// Older versions wrote the entry without the argument.
fn starts(entry: &str, exe: &Path) -> bool {
    entry.eq_ignore_ascii_case(&run_entry(exe)) || entry.eq_ignore_ascii_case(&format!("\"{}\"", exe.display()))
}
/// Windows always has a tray, and the icon returns by itself when the taskbar starts again.
pub fn watch_tray(tell: impl Fn(bool) -> bool + Send + 'static) {
    tell(true);
}
pub fn start_at_sign_in(on: bool) -> Result<()> {
    let name = HSTRING::from(APP_NAME);
    unsafe {
        if !on {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name);
            return Ok(());
        }
        let v: Vec<u16> = run_entry(&std::env::current_exe()?).encode_utf16().chain([0]).collect();
        Ok(RegSetKeyValueW(HKEY_CURRENT_USER, RUN, &name, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok()?)
    }
}
/// The user's own Videos folder, wherever Windows keeps it.
pub fn videos() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Some(s.ok()?.into())
    }
}
/// The local time in a form that sorts, like `2026-12-27 18:50:15`.
pub fn stamp() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
/// Windows' own folder window. Nothing when the user cancels.
pub fn pick_folder(window: isize, now: &Path) -> Result<Option<PathBuf>> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let r = (|| -> Result<Option<PathBuf>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(now), None) {
                let _ = d.SetFolder(&i);
            }
            if let Err(e) = d.Show(Some(HWND(window as _))) {
                return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(None) } else { Err(e.into()) };
            }
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string();
            CoTaskMemFree(Some(p.0 as _));
            Ok(Some(s?.into()))
        })();
        CoUninitialize();
        r
    }
}
/// Opens the folder with this file selected.
pub fn show_file(file: &Path) {
    let file = HSTRING::from(file);
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        let id = ILCreateFromPathW(&file);
        if !id.is_null() {
            let _ = SHOpenFolderAndSelectItems(id, None, 0);
            ILFree(Some(id));
        }
        CoUninitialize();
    });
}
/// Only called with addresses and folders fixed in this program.
pub fn open(what: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_its_own_start_entry_in_both_forms() {
        let exe = Path::new(r"C:\Apps\iris-desktop.exe");
        assert_eq!(run_entry(exe), r#""C:\Apps\iris-desktop.exe" --background"#);
        assert!(starts(&run_entry(exe), exe) && starts(r#""c:\apps\iris-desktop.exe""#, exe));
        assert!(!starts(r#""C:\Other\iris-desktop.exe" --background"#, exe) && !starts("", exe));
    }
    #[test]
    fn finds_only_its_own_active_block_rules() {
        let exe = Path::new(r"C:\Apps\iris-desktop.exe");
        let rule = |a: &str, on: &str, dir: &str, app: &str| {
            format!("v2.33|Action={a}|Active={on}|Dir={dir}|Protocol=6|Profile=Private|App={app}|Name=Iris|")
        };
        assert!(blocks(&rule("Block", "TRUE", "In", r"c:\apps\iris-desktop.exe"), exe));
        for r in [
            rule("Allow", "TRUE", "In", r"C:\Apps\iris-desktop.exe"),
            rule("Block", "FALSE", "In", r"C:\Apps\iris-desktop.exe"),
            rule("Block", "TRUE", "Out", r"C:\Apps\iris-desktop.exe"),
            rule("Block", "TRUE", "In", r"C:\Other\iris-desktop.exe"),
            String::new(),
        ] {
            assert!(!blocks(&r, exe), "{r}");
        }
    }
}
