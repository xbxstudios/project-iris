//! Installs the webcam's own driver, which gives the camera its plain name for good. All changes need admin rights.
//!
//! The driver package is signed on this PC by `driver.ps1`, with a certificate made for it alone.
use crate::webcam::{bundled, known};
use anyhow::{bail, ensure, Context, Result};
use iris_driver::{inf, DLL, HARDWARE_ID, PACKAGE};
use std::{os::windows::process::CommandExt, path::Path};
use windows::{
    core::{w, GUID, HSTRING, PCWSTR},
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Security::Cryptography::*,
        System::Threading::CREATE_NO_WINDOW,
        UI::Shell::FOLDERID_System,
    },
};

/// Windows' own class for cameras.
const CLASS: GUID = GUID::from_u128(0xca3e7ab9_b4c3_4ae6_8251_579ef933890f);
const PROBLEM: &str = "driver-log.txt";
/// Also how the certificate is found again, so changing it leaves the old one behind.
const SUBJECT: &str = "Iris webcam driver (made on this PC)";

struct Devices(HDEVINFO);
impl Drop for Devices {
    fn drop(&mut self) {
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}
fn blank() -> SP_DEVINFO_DATA {
    SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() }
}
fn text(b: &[u8]) -> String {
    String::from_utf16_lossy(
        &b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>(),
    )
}
fn bytes(s: &str, zeros: usize) -> Vec<u8> {
    s.encode_utf16().chain(std::iter::repeat_n(0, zeros)).flat_map(u16::to_le_bytes).collect()
}

/// Every camera device made by this app, also one whose installation stopped halfway, with the INF file Windows keeps for it.
fn ours() -> Result<(Devices, Vec<(SP_DEVINFO_DATA, Option<String>)>)> {
    unsafe {
        let set = Devices(SetupDiGetClassDevsW(Some(&CLASS), PCWSTR::null(), None, SETUP_DI_GET_CLASS_DEVS_FLAGS(0))?);
        let mut found = vec![];
        for i in 0.. {
            let mut d = blank();
            if SetupDiEnumDeviceInfo(set.0, i, &mut d).is_err() {
                break;
            }
            let mut b = [0u8; 1024];
            if SetupDiGetDeviceRegistryPropertyW(set.0, &d, SPDRP_HARDWAREID, None, Some(&mut b), None).is_err()
                || !text(&b).eq_ignore_ascii_case(HARDWARE_ID)
            {
                continue;
            }
            let (mut b, mut kind) = ([0u8; 1024], DEVPROPTYPE::default());
            let inf =
                SetupDiGetDevicePropertyW(set.0, &d, &DEVPKEY_Device_DriverInfPath, &mut kind, Some(&mut b), None, 0)
                    .is_ok()
                    .then(|| text(&b));
            found.push((d, inf));
        }
        Ok((set, found))
    }
}
/// Whether the driver delivers the camera, instead of Windows' own way.
pub fn installed() -> bool {
    ours().is_ok_and(|(_, v)| v.iter().any(|(_, inf)| inf.is_some()))
}

/// Needs admin rights. Leaves the driver and its certificate behind on success, and nothing on failure.
pub fn install(dir: &Path, name: &str, clsid: &str) -> Result<()> {
    remove(dir)?;
    let r = prepare(dir, name, clsid)
        .and_then(|()| add(&dir.join("driver").join("package").join(format!("{PACKAGE}.inf"))));
    if r.is_err() {
        let _ = remove(dir);
    }
    r
}
fn prepare(dir: &Path, name: &str, clsid: &str) -> Result<()> {
    let work = dir.join("driver");
    let parts = work.join("package");
    std::fs::create_dir_all(&parts)?;
    std::fs::copy(bundled(DLL)?, parts.join(DLL)).context("the driver is missing beside the program")?;
    std::fs::write(parts.join(format!("{PACKAGE}.inf")), inf(name, clsid))?;
    let script = work.join("sign.ps1");
    std::fs::write(&script, include_str!("driver.ps1"))?;
    let shell = known(&FOLDERID_System)?.join("WindowsPowerShell").join("v1.0");
    // Only Windows' own modules: the user's could be changed by any program, and this runs with admin rights.
    let o = std::process::Command::new(shell.join("powershell.exe"))
        .env("PSModulePath", shell.join("Modules"))
        .creation_flags(CREATE_NO_WINDOW.0)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Folder")
        .arg(&work)
        .args(["-Package", PACKAGE, "-Subject", SUBJECT])
        .output()?;
    ensure!(
        o.status.success(),
        "the driver could not be signed: {}",
        String::from_utf8_lossy(&o.stderr).split_whitespace().collect::<Vec<_>>().join(" ")
    );
    Ok(())
}
fn add(inf: &Path) -> Result<()> {
    unsafe {
        let set = Devices(SetupDiCreateDeviceInfoList(Some(&CLASS), None)?);
        let mut d = blank();
        SetupDiCreateDeviceInfoW(set.0, w!("Camera"), &CLASS, PCWSTR::null(), None, DICD_GENERATE_ID, Some(&mut d))?;
        // A list of texts, so it ends with two zeros.
        SetupDiSetDeviceRegistryPropertyW(set.0, &mut d, SPDRP_HARDWAREID, Some(&bytes(HARDWARE_ID, 2)))?;
        SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set.0, Some(&d))?;
        // Fails instead of asking, which would only happen if Windows did not trust the signature.
        let mut restart = Default::default();
        UpdateDriverForPlugAndPlayDevicesW(
            None,
            &HSTRING::from(HARDWARE_ID),
            &HSTRING::from(inf),
            INSTALLFLAG_FORCE | INSTALLFLAG_NONINTERACTIVE,
            Some(&mut restart),
        )
        .context("Windows did not accept the driver")?;
        if restart.as_bool() {
            bail!("Windows wants a restart before it uses the driver")
        }
        Ok(())
    }
}

/// Needs admin rights. Removes the device, the driver and the certificate. Having none is fine.
pub fn remove(dir: &Path) -> Result<()> {
    let (set, found) = ours()?;
    for (d, inf) in &found {
        unsafe {
            SetupDiCallClassInstaller(DIF_REMOVE, set.0, Some(d))
                .context("the webcam's device could not be removed")?;
            // Windows renames installed INF files. Anything else would not be ours to delete.
            if let Some(i) = inf.as_ref().filter(|i| i.to_ascii_lowercase().starts_with("oem")) {
                let _ = SetupUninstallOEMInfW(&HSTRING::from(i.as_str()), SUOI_FORCEDELETE, None);
            }
        }
    }
    for store in [w!("My"), w!("Root"), w!("TrustedPublisher")] {
        forget(store);
    }
    let _ = std::fs::remove_dir_all(dir.join("driver"));
    Ok(())
}
fn forget(store: PCWSTR) {
    unsafe {
        let Ok(s) = CertOpenStore(
            CERT_STORE_PROV_SYSTEM_W,
            CERT_QUERY_ENCODING_TYPE(0),
            None,
            CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_LOCAL_MACHINE) | CERT_STORE_OPEN_EXISTING_FLAG,
            Some(store.as_ptr() as _),
        ) else {
            return;
        };
        let who = HSTRING::from(SUBJECT);
        loop {
            let c = CertFindCertificateInStore(
                s,
                X509_ASN_ENCODING,
                0,
                CERT_FIND_SUBJECT_STR_W,
                Some(who.as_ptr() as _),
                None,
            );
            // Deleting also frees it.
            if c.is_null() || CertDeleteCertificateFromStore(c).is_err() {
                break;
            }
        }
        let _ = CertCloseStore(Some(s), 0);
    }
}

/// Keeps what went wrong where the user can find it, because the admin half has no window.
pub fn write_problem(dir: &Path, what: &str) {
    let _ = std::fs::write(dir.join(PROBLEM), what);
}
pub fn problem(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(PROBLEM)).ok()
}
pub fn forget_problem(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(PROBLEM));
}
