//! Memory shared between the app, which writes finished frames, and the camera source inside the Windows camera service.
//! Only a service may create memory that is visible across sessions, so the source creates it and the app attaches.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::{Memory::*, SystemInformation::GetTickCount64, Threading::*},
    },
};

pub use crate::picture::{H, LEN, W};
const SLOTS: usize = 3;
const HEAD: usize = 4096;
const BYTES: usize = HEAD + LEN * SLOTS;
/// A new layout needs a new number, so an old camera DLL and a new app never read each other's memory.
const NAME: &str = "Iris.Webcam.1";
/// Tests run without a service, so they stay inside their own session.
#[doc(hidden)]
pub static LOCAL: AtomicBool = AtomicBool::new(false);
/// The memory has one name, so only one test at a time may use it.
#[cfg(test)]
pub(crate) static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[repr(C)]
struct Ctl {
    frame: AtomicU64,
    reader: AtomicU64,
    seq: AtomicU64,
    latest: AtomicU32,
    // Added later. An older camera leaves these at zero, so the layout kept its number.
    noted: AtomicU64,
    notes: [[AtomicU64; 2]; NOTES],
}
const NOTES: usize = 64;

/// What happens to the camera while an app opens it. The app logs it, because the camera has no log of its own.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Opened = 1,
    /// With the frame rate.
    Started,
    /// The first picture of any kind, usually the placeholder.
    First,
    /// The first picture from the phone.
    Phone,
    Paused,
    Stopped,
    Closed,
    /// With the error code.
    Failed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// Milliseconds since Windows started.
    pub at: u64,
    pub step: Step,
    pub value: u32,
}
impl Note {
    pub(crate) fn now(step: Step, value: u32) -> Self {
        Note { at: unsafe { GetTickCount64() }, step, value }
    }
}

pub struct Link {
    map: HANDLE,
    ptr: *mut u8,
    evt: HANDLE,
}
// Fields inside are atomic, and a slot is only read after it has been published.
unsafe impl Send for Link {}
unsafe impl Sync for Link {}

fn names() -> (HSTRING, HSTRING) {
    let s = if LOCAL.load(Relaxed) { "Local" } else { "Global" };
    (format!("{s}\\{NAME}").into(), format!("{s}\\{NAME}.Frame").into())
}
fn recent(t: &AtomicU64, ms: u64) -> bool {
    unsafe { GetTickCount64() }.saturating_sub(t.load(Acquire)) < ms
}
fn stamp(t: &AtomicU64) {
    t.store(unsafe { GetTickCount64() }, Release)
}

impl Link {
    /// The service side. Full access for the system and the camera service, reading and writing for people signed in at this PC.
    pub(crate) fn create() -> Result<Self> {
        unsafe {
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:(A;;GA;;;SY)(A;;GA;;;LS)(A;;GRGW;;;IU)"),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )?;
            let sa = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: false.into(),
            };
            let (map, evt) = names();
            let r = (|| {
                let map = Owned::new(CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    Some(&sa),
                    PAGE_READWRITE,
                    0,
                    BYTES as u32,
                    &map,
                )?);
                Self::view(map, Owned::new(CreateEventW(Some(&sa), false, false, &evt)?))
            })();
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            r
        }
    }
    /// The app side. Fails until an app has opened the camera.
    pub fn attach() -> Result<Self> {
        let (map, evt) = names();
        unsafe {
            let map = Owned::new(OpenFileMappingW((FILE_MAP_READ | FILE_MAP_WRITE).0, false, &map)?);
            Self::view(map, Owned::new(OpenEventW(EVENT_MODIFY_STATE, false, &evt)?))
        }
    }
    unsafe fn view(map: Owned<HANDLE>, evt: Owned<HANDLE>) -> Result<Self> {
        let v = MapViewOfFile(*map, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, BYTES);
        if v.Value.is_null() {
            return Err(Error::from_thread());
        }
        let l = Link { map: *map, ptr: v.Value as _, evt: *evt };
        std::mem::forget((map, evt));
        Ok(l)
    }
    fn ctl(&self) -> &Ctl {
        unsafe { &*(self.ptr as *const Ctl) }
    }
    unsafe fn slot(&self, i: usize) -> *mut u8 {
        self.ptr.add(HEAD + (i % SLOTS) * LEN)
    }

    /// True while some app is reading the camera.
    pub fn wanted(&self) -> bool {
        recent(&self.ctl().reader, 1000)
    }
    /// Keeps the last picture up while the phone is connected but no new frame came.
    pub fn hold(&self) {
        stamp(&self.ctl().frame)
    }
    /// Writes into a slot nobody reads, then publishes it.
    pub fn write<E>(&self, fill: impl FnOnce(&mut [u8]) -> std::result::Result<(), E>) -> std::result::Result<(), E> {
        let (c, next) = (self.ctl(), (self.ctl().latest.load(Relaxed) as usize + 1) % SLOTS);
        fill(unsafe { std::slice::from_raw_parts_mut(self.slot(next), LEN) })?;
        c.latest.store(next as u32, Release);
        c.seq.fetch_add(1, Release);
        stamp(&c.frame);
        unsafe {
            let _ = SetEvent(self.evt);
        }
        Ok(())
    }

    /// The notes after number `from`, which moves on. Each is given out once.
    pub fn notes(&self, from: &mut u64) -> Vec<Note> {
        use Step::*;
        let (c, mut all) = (self.ctl(), vec![]);
        let end = c.noted.load(Acquire);
        *from = (*from).max(end.saturating_sub(NOTES as u64));
        while *from < end {
            let [head, value] = &c.notes[*from as usize % NOTES];
            let h = head.swap(0, AcqRel);
            // Still being written.
            if h == 0 {
                break;
            }
            *from += 1;
            let steps = [Opened, Started, First, Phone, Paused, Stopped, Closed, Failed];
            if let Some(step) = steps.into_iter().find(|s| *s as u64 == h & 0xff) {
                all.push(Note { at: h >> 8, step, value: value.load(Relaxed) as u32 });
            }
        }
        all
    }
    pub(crate) fn note(&self, n: Note) {
        let c = self.ctl();
        let [head, value] = &c.notes[c.noted.fetch_add(1, AcqRel) as usize % NOTES];
        value.store(n.value as u64, Relaxed);
        head.store(n.at << 8 | n.step as u64, Release);
    }

    pub(crate) fn seq(&self) -> u64 {
        self.ctl().seq.load(Acquire)
    }
    pub(crate) fn reading(&self) {
        stamp(&self.ctl().reader)
    }
    pub(crate) fn wait(&self, ms: u32) {
        unsafe {
            WaitForSingleObject(self.evt, ms);
        }
    }
    /// The newest frame, unless the app has gone quiet.
    pub(crate) fn newest(&self) -> Option<*const u8> {
        let c = self.ctl();
        (c.seq.load(Acquire) > 0 && recent(&c.frame, 500))
            .then(|| unsafe { self.slot(c.latest.load(Acquire) as usize) as _ })
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.ptr as _ });
            let _ = CloseHandle(self.map);
            let _ = CloseHandle(self.evt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_written_frame_is_the_newest_until_the_app_goes_quiet() {
        let _alone = ALONE.lock();
        LOCAL.store(true, Relaxed);
        assert!(Link::attach().is_err(), "nothing to attach to before the camera is opened");
        let cam = Link::create().unwrap();
        let app = Link::attach().unwrap();
        assert!(cam.newest().is_none() && !app.wanted());
        let (mut from, note) = (0, |value| Note { at: 7, step: Step::Failed, value });
        (0..3).for_each(|v| cam.note(note(v)));
        assert_eq!(app.notes(&mut from), [0, 1, 2].map(note));
        assert!(app.notes(&mut from).is_empty(), "each only once");
        (0..100).for_each(|v| cam.note(note(v)));
        assert_eq!(app.notes(&mut from), (36..100).map(note).collect::<Vec<_>>(), "the newest ones stay");
        cam.reading();
        assert!(app.wanted());
        for v in 1..=5u8 {
            app.write(|b| {
                b.fill(v);
                Ok::<_, ()>(())
            })
            .unwrap();
            let p = cam.newest().unwrap();
            assert_eq!(unsafe { (*p, *p.add(LEN - 1)) }, (v, v));
        }
        assert!(app.write(|_| Err(())).is_err());
        assert_eq!(unsafe { *cam.newest().unwrap() }, 5, "a failed frame is never shown");
        std::thread::sleep(std::time::Duration::from_millis(550));
        assert!(cam.newest().is_none());
        app.hold();
        assert_eq!(unsafe { *cam.newest().unwrap() }, 5);
    }
}
