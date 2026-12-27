//! Keeps the webcam running as long as Iris does, so another app gets a picture at once. Windows can need many seconds to
//! start a camera that nobody used for a while.
//! Iris opens it like any other app, but only as a guest: whoever uses the camera still decides about its format.
use anyhow::{bail, Context, Result};
use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst},
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::{GUID, PWSTR},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};
use windows_core::{implement, Ref};

/// `MF_DEVSOURCE_ATTRIBUTE_FRAMESERVER_SHARE_MODE`, which the bindings lack.
const SHARED: GUID = GUID::from_u128(0x44d1a9bc_2999_4238_ae43_0730ceb2ab1b);

/// How many steps need the camera to be free right now.
static PAUSED: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
/// Whether another program gets pictures from the camera, once Windows has said so.
static OTHERS: Mutex<Option<bool>> = Mutex::new(None);

/// While this lives, Iris itself does not use the camera.
pub struct Pause(());
pub fn pause() -> Pause {
    PAUSED.fetch_add(1, SeqCst);
    let t = Instant::now();
    while HELD.load(SeqCst) && t.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Pause(())
}
impl Drop for Pause {
    fn drop(&mut self) {
        PAUSED.fetch_sub(1, SeqCst);
    }
}

/// Whether another program uses the camera. `read` says whether anybody at all reads it, Iris included.
pub(crate) fn in_use(read: bool) -> bool {
    judge(read, *OTHERS.lock().unwrap(), HELD.load(SeqCst))
}
fn judge(read: bool, others: Option<bool>, held: bool) -> bool {
    read && others.unwrap_or(!held)
}

/// Windows calls this whenever a program starts or stops using a camera.
#[implement(IMFSensorActivitiesReportCallback)]
struct Watch(String);
impl IMFSensorActivitiesReportCallback_Impl for Watch_Impl {
    fn OnActivitiesReport(&self, r: Ref<'_, IMFSensorActivitiesReport>) -> windows::core::Result<()> {
        let r = r.ok()?;
        unsafe {
            for i in 0..r.GetCount()? {
                let cam = r.GetActivityReport(i)?;
                let (mut name, mut n) = ([0u16; 256], 0);
                cam.GetFriendlyName(&mut name, &mut n)?;
                let name = String::from_utf16_lossy(&name);
                if !super::is_ours(name.split('\0').next().unwrap_or_default(), &self.0) {
                    continue;
                }
                let mut used = false;
                for p in 0..cam.GetProcessCount()? {
                    let p = cam.GetProcessActivity(p)?;
                    used |= p.GetStreamingState()?.as_bool() && p.GetProcessId()? != std::process::id();
                }
                *OTHERS.lock().unwrap() = Some(used);
            }
        }
        Ok(())
    }
}

/// The address Windows gave the camera.
fn link(name: &str) -> Result<Vec<u16>> {
    let d = super::find(name)?.context("Windows does not list it")?.1;
    unsafe {
        let (mut s, mut n) = (PWSTR::null(), 0);
        d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, &mut s, &mut n)?;
        let v = s.as_wide().iter().copied().chain([0]).collect();
        CoTaskMemFree(Some(s.0 as _));
        Ok(v)
    }
}
/// Opens the camera and stays until something fails or somebody needs it to be free.
fn stay(name: &str) -> Result<()> {
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 3)?;
        let (a, link) = (a.unwrap(), link(name)?);
        a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        a.SetString(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, windows::core::PCWSTR(link.as_ptr()))?;
        a.SetUINT32(&SHARED, 1)?;
        let source = MFCreateDeviceSource(&a)?;
        let r = MFCreateSourceReaderFromMediaSource(&source, None).map_err(anyhow::Error::from).and_then(|r| read(&r));
        let _ = source.Shutdown();
        r
    }
}
fn read(r: &IMFSourceReader) -> Result<()> {
    let t = Instant::now();
    let mut first = true;
    while PAUSED.load(SeqCst) == 0 {
        let (mut flags, mut s) = (0, None);
        unsafe {
            r.ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0, None, Some(&mut flags), None, Some(&mut s))?
        };
        if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 {
            bail!("the picture stopped")
        }
        if s.is_some() && std::mem::take(&mut first) {
            log::info!("webcam: kept ready, after {} ms", t.elapsed().as_millis());
        }
        // The pictures are not needed, only that the camera goes on.
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Starts keeping it ready. Call it once.
pub fn hold(name: &str) {
    let name = name.to_owned();
    std::thread::spawn(move || {
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() || MFStartup(MF_VERSION, 0).is_err() {
                return;
            }
        }
        let watch =
            unsafe { MFCreateSensorActivityMonitor(&IMFSensorActivitiesReportCallback::from(Watch(name.clone()))) }
                .and_then(|m| unsafe { m.Start() }.map(|_| m));
        if let Err(e) = &watch {
            log::warn!("webcam: Windows does not say who uses it: {e}");
        }
        let (mut wait, mut said) = (2, String::new());
        loop {
            if PAUSED.load(SeqCst) == 0 && super::installed() != super::Installed::No {
                HELD.store(true, SeqCst);
                let (t, r) = (Instant::now(), stay(&name));
                HELD.store(false, SeqCst);
                match r {
                    Ok(()) => (wait, said) = (2, String::new()),
                    Err(e) => {
                        let e = format!("{e:#}");
                        if e != said {
                            log::warn!("webcam: could not be kept ready: {e}");
                            said = e;
                        }
                        // It worked for a while, so it is worth trying again soon.
                        wait = if t.elapsed() > Duration::from_secs(60) { 2 } else { (wait * 2).min(30) };
                        std::thread::sleep(Duration::from_secs(wait));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iris_itself_does_not_count_as_a_user() {
        assert!(!judge(true, Some(false), true) && judge(true, Some(true), true));
        // Windows said nothing: whoever reads it is somebody else, unless it is Iris.
        assert!(!judge(true, None, true) && judge(true, None, false));
        assert!(!judge(false, Some(true), true), "nobody reads it any more");
    }
    #[test]
    fn a_pause_lasts_as_long_as_somebody_needs_it() {
        let (a, b) = (pause(), pause());
        drop(a);
        assert_eq!(PAUSED.load(SeqCst), 1);
        drop(b);
        assert_eq!(PAUSED.load(SeqCst), 0);
    }
}
