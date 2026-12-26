//! Throwaway: can the "(Windows Virtual Camera)" suffix be overridden? Never streams; every camera is removed at the end.
#![allow(dead_code)]
#[path = "../../../shared.rs"]
mod shared;
use shared::CLSID_STR;
use windows::{core::*, Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::*}, Media::MediaFoundation::*, System::Com::*}};
fn bytes(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
unsafe fn names(tag: &str) -> Result<Option<String>> {
    let mut a = None; MFCreateAttributes(&mut a, 1)?; let a = a.unwrap();
    a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
    let (mut p, mut n) = (std::ptr::null_mut(), 0); MFEnumDeviceSources(&a, &mut p, &mut n)?;
    let mut link = None;
    for d in std::slice::from_raw_parts_mut(p, n as usize) { let d = d.take().unwrap();
        let get = |k: &GUID| -> Result<String> { let (mut s, mut l) = (PWSTR::null(), 0); d.GetAllocatedString(k, &mut s, &mut l)?; Ok(s.to_string()?) };
        let name = get(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)?;
        if name.contains("NameTest") || name.contains("Clean") { println!("  [{tag}] seen by apps as: {name}"); link = Some(get(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK)?); } }
    if link.is_none() { println!("  [{tag}] not listed"); }
    Ok(link)
}
/// What an installer would do: a system-lifetime camera, renamed with admin rights, reopened later by the normal app.
unsafe fn installer(mode: &str) -> Result<()> {
    let wait = || std::thread::sleep(std::time::Duration::from_millis(1500));
    for (name, clean) in [("NameTestP", "CleanP"), ("NameTestQ", "CleanQ")] {
        let make = || MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, MFVirtualCameraLifetime_System, MFVirtualCameraAccess_CurrentUser, &HSTRING::from(name), &HSTRING::from(CLSID_STR), None);
        if mode == "list" { names(mode)?; return Ok(()); }
        println!("{mode} {name}");
        let cam = make()?;
        if mode == "remove" { println!("  Remove: {:?}", cam.Remove()); let _ = cam.Shutdown(); continue; }
        if mode == "admin" && name == "NameTestP" { println!("  AddProperty: {:?}", cam.AddProperty(&DEVPKEY_DeviceInterface_FriendlyName, DEVPROP_TYPE_STRING, &bytes(clean)));
            println!("  AddRegistryEntry: {:?}", cam.AddRegistryEntry(w!("FriendlyName"), PCWSTR::null(), 1, &bytes(clean))); }
        println!("  Start: {:?}", cam.Start(None)); wait();
        let link = names("start")?;
        if mode == "admin" && name == "NameTestQ" { if let Some(l) = link {
            println!("  set property: {:?}", CM_Set_Device_Interface_PropertyW(&HSTRING::from(l), &DEVPKEY_DeviceInterface_FriendlyName, DEVPROP_TYPE_STRING, Some(&bytes(clean)), 0)); wait(); names("after set")?; } }
        println!("  Stop: {:?}", cam.Stop()); wait(); println!("  Start again: {:?}", cam.Start(None)); wait(); names("restarted")?;
        let _ = cam.Shutdown();
    }
    if mode == "remove" { wait(); names("after remove")?; }
    Ok(())
}
fn main() -> Result<()> { unsafe {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
    if let Some(m) = std::env::args().nth(1) { return installer(&m); }
    for v in 0..4 {
        println!("variant {v}: {}", ["plain", "AddProperty", "AddRegistryEntry", "set interface property after start"][v]);
        let cam = MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, MFVirtualCameraLifetime_Session, MFVirtualCameraAccess_CurrentUser, &HSTRING::from(format!("NameTest{v}")), &HSTRING::from(CLSID_STR), None)?;
        let want = bytes(&format!("Clean{v}"));
        if v == 1 { println!("  AddProperty: {:?}", cam.AddProperty(&DEVPKEY_DeviceInterface_FriendlyName, DEVPROP_TYPE_STRING, &want)); }
        if v == 2 { println!("  AddRegistryEntry: {:?}", cam.AddRegistryEntry(w!("FriendlyName"), PCWSTR::null(), 1, &want)); }
        println!("  Start: {:?}", cam.Start(None)); std::thread::sleep(std::time::Duration::from_millis(1500));
        let link = names("start")?;
        if let (3, Some(l)) = (v, link) {
            println!("  set as normal user: {:?}", CM_Set_Device_Interface_PropertyW(&HSTRING::from(l), &DEVPKEY_DeviceInterface_FriendlyName, DEVPROP_TYPE_STRING, Some(&want), 0));
            std::thread::sleep(std::time::Duration::from_millis(800)); names("after set")?;
        }
        println!("  Remove: {:?}", cam.Remove()); let _ = cam.Shutdown();
    }
    std::thread::sleep(std::time::Duration::from_millis(800)); names("after cleanup")?; Ok(())
} }
