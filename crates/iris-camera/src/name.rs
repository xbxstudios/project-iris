//! Windows adds "(Windows Virtual Camera)" to the camera's name. A camera created with admin rights may carry its own
//! name instead, until the Windows camera service restarts. So the installer sets up a task that runs this again.
use crate::CLSID_TEXT;
use windows::{
    core::*,
    Win32::{
        Foundation::{HINSTANCE, HWND},
        Media::MediaFoundation::*,
        System::Com::*,
    },
};

/// Stays listed while the app is closed and shows the placeholder then, so other apps keep it selected.
pub fn camera(name: &str) -> Result<IMFVirtualCamera> {
    unsafe {
        MFCreateVirtualCamera(
            MFVirtualCameraType_SoftwareCameraSource,
            MFVirtualCameraLifetime_System,
            MFVirtualCameraAccess_CurrentUser,
            &HSTRING::from(name),
            &HSTRING::from(CLSID_TEXT),
            None,
        )
    }
}
/// Creates the camera again under exactly this name. Needs admin rights, COM and Media Foundation.
pub fn restore(name: &str) -> Result<()> {
    unsafe {
        if let Ok(old) = camera(name) {
            let _ = old.Remove();
        }
        let c = camera(name)?;
        let text: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        c.AddRegistryEntry(w!("FriendlyName"), PCWSTR::null(), 1, &text)?;
        c.Start(None)
    }
}

/// What the task runs: `rundll32 iris_camera.dll,RestoreCameraName <name>`. No extra program is needed that way.
/// # Safety
/// Called by rundll32 with a valid command line.
#[no_mangle]
pub unsafe extern "system" fn RestoreCameraNameW(_: HWND, _: HINSTANCE, name: PCWSTR, _: i32) {
    let Ok(name) = name.to_string() else { return };
    if name.trim().is_empty()
        || CoInitializeEx(None, COINIT_MULTITHREADED).is_err()
        || MFStartup(MF_VERSION, 0).is_err()
    {
        return;
    }
    let _ = restore(name.trim());
}
