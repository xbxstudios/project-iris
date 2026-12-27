//! The virtual webcam on Linux. The kernel module v4l2loopback offers a camera that shows whatever is written to it, and
//! every program that knows webcams can use that.
use anyhow::{bail, Context, Result};
use iris_camera::picture::{placeholder, H, W};
use iris_core::APP_NAME;
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering::SeqCst},
    time::{Duration, Instant},
};

/// While the module is taken out or put in, nobody may have the camera open. Not even this app.
static HANDS_OFF: AtomicBool = AtomicBool::new(false);
/// Without new pictures the last one is repeated this often, so programs don't think the camera hangs.
const REPEAT: Duration = Duration::from_millis(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Installed {
    No,
    Outdated,
    Yes,
}

pub(crate) fn device() -> Option<PathBuf> {
    std::fs::read_dir("/sys/class/video4linux")
        .ok()?
        .flatten()
        .find(|d| {
            std::fs::canonicalize(d.path()).is_ok_and(|p| p.starts_with("/sys/devices/virtual"))
                && std::fs::read_to_string(d.path().join("name")).is_ok_and(|n| n.trim() == APP_NAME)
        })
        .map(|d| Path::new("/dev").join(d.file_name()))
}
pub fn installed() -> Installed {
    if device().is_some() {
        Installed::Yes
    } else {
        Installed::No
    }
}
/// On Linux `elevate` already says why it failed.
pub fn setup_problem(_: &str) -> Option<String> {
    None
}
/// Says how other apps see the camera. Linux keeps its name, so there is nothing to repair.
pub fn ensure(name: &str) -> Result<String> {
    device().context("The webcam is not there. Set it up again.")?;
    Ok(name.into())
}

/// A camera on Linux starts at once, so there is nothing to keep ready.
pub fn hold(_: &str) {}
pub struct Pause(());
pub fn pause() -> Pause {
    Pause(())
}

/// Whether another program of this user has the camera open.
fn used(dev: &Path) -> bool {
    let me = std::process::id().to_string();
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|p| p.file_name().to_str().is_some_and(|n| n != me && n.bytes().all(|b| b.is_ascii_digit())))
        .any(|p| {
            std::fs::read_dir(p.path().join("fd"))
                .into_iter()
                .flatten()
                .flatten()
                .any(|f| std::fs::read_link(f.path()).is_ok_and(|l| l == dev))
        })
}

/// Looks for the camera and its users once a second.
#[derive(Default)]
pub(crate) struct Watch {
    at: Option<Instant>,
    seen: Seen,
}
#[derive(Default, Clone)]
pub(crate) struct Seen {
    dev: Option<PathBuf>,
    used: bool,
}
impl Watch {
    pub fn look(&mut self) -> Seen {
        if HANDS_OFF.load(SeqCst) {
            *self = Self::default();
            return Seen::default();
        }
        if self.at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            let dev = device();
            self.seen = Seen { used: dev.as_deref().is_some_and(used), dev };
            self.at = Some(Instant::now());
        }
        self.seen.clone()
    }
}

#[derive(Default)]
pub(crate) struct Feed {
    out: Option<(PathBuf, File)>,
    used: bool,
    pub live: bool,
    last: Option<(Vec<u8>, Instant)>,
    empty: Vec<u8>,
    wrote: Option<Instant>,
}
impl Feed {
    /// Whether somebody is watching and wants the phone's picture.
    pub fn wanted(&self) -> bool {
        self.live && self.used && self.out.is_some()
    }
    pub fn set_live(&mut self, on: bool) {
        self.live = on;
        if !on {
            self.last = None;
        }
    }
    /// Takes a finished NV12 picture.
    pub fn write(&mut self, nv12: Vec<u8>) {
        let px = packed(&nv12);
        self.put(&px);
        self.last = Some((px, Instant::now()));
    }
    /// Tells whether another program is using the camera, and repeats a picture for it if no new one came.
    pub fn beat(&mut self, seen: Seen) -> bool {
        if self.out.as_ref().map(|o| &o.0) != seen.dev.as_ref() {
            (self.out, self.wrote) = (
                seen.dev.and_then(|d| match open(&d) {
                    Ok(f) => Some((d, f)),
                    Err(e) => {
                        log::error!("webcam: {e:#}");
                        None
                    }
                }),
                None,
            );
        }
        self.used = seen.used && self.out.is_some();
        // The camera is only listed as one once it has a picture, so the first is written even while nobody looks.
        if self.out.is_some() && self.wrote.is_none_or(|t| self.used && t.elapsed() > REPEAT) {
            match self.last.take().filter(|_| self.live) {
                Some(l) => {
                    self.put(&l.0);
                    self.last = Some(l);
                }
                None => {
                    if self.empty.is_empty() {
                        self.empty = packed(&placeholder());
                    }
                    let e = std::mem::take(&mut self.empty);
                    self.put(&e);
                    self.empty = e;
                }
            }
        }
        self.used
    }
    fn put(&mut self, px: &[u8]) {
        let Some((_, f)) = &mut self.out else { return };
        self.wrote = Some(Instant::now());
        if let Err(e) = f.write_all(px) {
            if e.kind() != std::io::ErrorKind::WouldBlock {
                log::error!("webcam: {e}");
                self.out = None;
            }
        }
    }
}

/// NV12 to YUYV, the format every program with webcam support reads.
fn packed(nv12: &[u8]) -> Vec<u8> {
    let (y, uv) = nv12.split_at(W * H);
    let mut out = vec![0; W * H * 2];
    for (row, to) in out.chunks_exact_mut(W * 2).enumerate() {
        let (y, uv) = (&y[row * W..][..W], &uv[row / 2 * W..][..W]);
        for ((to, y), c) in to.chunks_exact_mut(4).zip(y.chunks_exact(2)).zip(uv.chunks_exact(2)) {
            to.copy_from_slice(&[y[0], c[0], y[1], c[1]]);
        }
    }
    out
}

/// `struct v4l2_format` from linux/videodev2.h, for a video output.
#[repr(C)]
struct Format {
    kind: u32,
    _pad: u32,
    width: u32,
    height: u32,
    pixels: u32,
    field: u32,
    line: u32,
    size: u32,
    space: u32,
    private: u32,
    flags: u32,
    matrix: u32,
    range: u32,
    transfer: u32,
    _rest: [u32; 38],
}
const _: () = assert!(size_of::<Format>() == 208 && cfg!(target_pointer_width = "64"));
const SET_FORMAT: libc::c_ulong = 0xC0D0_5605;

fn open(dev: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(dev)
        .with_context(|| format!("{} can’t be opened", dev.display()))?;
    // Output, no interlacing, BT.709 colors in the range video uses. The marker says that the last fields count.
    let want = Format {
        kind: 2,
        _pad: 0,
        width: W as u32,
        height: H as u32,
        pixels: u32::from_le_bytes(*b"YUYV"),
        field: 1,
        line: W as u32 * 2,
        size: (W * H * 2) as u32,
        space: 3,
        private: 0xfeed_cafe,
        flags: 0,
        matrix: 2,
        range: 2,
        transfer: 1,
        _rest: [0; 38],
    };
    let mut got = Format { ..want };
    if unsafe { libc::ioctl(f.as_raw_fd(), SET_FORMAT as _, &mut got) } != 0 {
        return Err(std::io::Error::last_os_error()).context("the webcam refused the picture format");
    }
    if (got.width, got.height, got.pixels) != (want.width, want.height, want.pixels) {
        bail!("the webcam is held by another program in {} × {}", got.width, got.height)
    }
    Ok(f)
}

/// Runs as the administrator. `$1` is the step and `$2` the camera's name.
const SETUP: &str = include_str!("webcam.sh");

/// Asks for the administrator's password and runs a script from this program. `None` when the user declines, otherwise its exit code.
pub fn as_admin(script: &str, args: &[&str]) -> Result<Option<i32>> {
    let s = Command::new("pkexec")
        .args(["/bin/sh", "-c", script, APP_NAME])
        .args(args)
        .status()
        .context("pkexec is missing, which asks for permission. It belongs to the package polkit.")?;
    // These two are pkexec's own.
    match s.code() {
        Some(126) => Ok(None),
        Some(127) => bail!("Linux did not give permission."),
        c => Ok(Some(c.unwrap_or(-1))),
    }
}

/// Sets the webcam up or removes it. `false` when the user declines.
pub fn elevate(step: &str, _window: isize) -> Result<bool> {
    let install = step == "--webcam-install";
    HANDS_OFF.store(true, SeqCst);
    // The next beat closes the camera.
    std::thread::sleep(Duration::from_millis(400));
    let r = as_admin(SETUP, &[if install { "install" } else { "remove" }, APP_NAME]);
    HANDS_OFF.store(false, SeqCst);
    match r? {
        None => return Ok(false),
        Some(0) => {}
        Some(10) => bail!("Install v4l2loopback first. The package is v4l2loopback-dkms, or v4l2loopback on Fedora."),
        Some(11) => bail!("Another program is using a virtual camera. Close it, then try again."),
        Some(12) => bail!("v4l2loopback is already set up for another program. The guide says how both can share it."),
        Some(13) => bail!("Linux did not load v4l2loopback. With Secure Boot, the module has to be signed first."),
        Some(c) => bail!("The webcam could not be changed (code {c})."),
    }
    for _ in 0..30 {
        if !install || device().is_some() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    bail!("The module was loaded, but no camera named {APP_NAME} appeared.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packing_keeps_every_pixel_in_place() {
        let mut p = vec![0u8; W * H * 3 / 2];
        (p[0], p[1], p[W], p[W * H], p[W * H + 1]) = (10, 20, 30, 40, 50);
        let y = packed(&p);
        assert_eq!(
            (&y[..4], &y[W * 2..W * 2 + 4]),
            (&[10, 40, 20, 50][..], &[30, 40, 0, 50][..]),
            "two rows share their colors"
        );
        let e = packed(&placeholder());
        assert_eq!(e[..4], [16, 128, 16, 128]);
        assert!(e.chunks_exact(2).any(|c| c[0] > 80), "the outline is there");
    }
}
