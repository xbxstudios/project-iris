//! Recording and snapshots of the finished picture on Linux. GStreamer encodes on threads of its own, with the graphics
//! card's encoder if it works. While recording, the file is a fragmented MP4, which stays readable if the app or the PC
//! stops. Afterwards it is repacked, without encoding again, into the plain MP4 every editor opens.
use crate::recording::{finish, part, Clock, Notify, SECOND};
pub use crate::recording::{rescue, Largest, Plan, Quality, RecordEvent};
use anyhow::{anyhow, bail, ensure, Context, Result};
use gstreamer::{self as gst, prelude::*, ClockTime};
use gstreamer_app::AppSrc;
use std::{
    ffi::CString,
    os::unix::ffi::OsStrExt,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

thread_local! { /// Tests can pretend this PC has no hardware encoder.
pub(crate) static SOFTWARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Pictures that may wait for the encoder.
const WAITING: u64 = 8;
/// How long the encoder may take to finish what it has.
const PATIENCE: Duration = Duration::from_secs(30);

/// Best first, with their settings. Those for hardware exist only where the hardware does. `live` means that every picture
/// has to come out before the next one goes in.
fn encoders((w, h): (u32, u32), fps: u32, bits: u32, live: bool) -> Vec<(&'static str, String)> {
    // A fragment starts at a full picture, so the distance between those is also what a crash can cost.
    let keys = if live { fps } else { fps * 2 };
    let kbit = bits / 1000;
    let speed = if live || w * h > 1920 * 1200 { "ultrafast" } else { "veryfast" };
    let mut v = vec![
        ("vah264enc", format!("bitrate={kbit} key-int-max={keys} b-frames=0")),
        ("vah264lpenc", format!("bitrate={kbit} key-int-max={keys} b-frames=0")),
        ("nvh264enc", format!("bitrate={kbit} gop-size={keys}{}", if live { " zerolatency=true" } else { "" })),
        ("vaapih264enc", format!("bitrate={kbit} keyframe-period={keys} max-bframes=0")),
    ];
    if cfg!(test) && SOFTWARE.get() {
        v.clear();
    }
    v.extend([
        (
            "x264enc",
            format!(
                "bitrate={kbit} key-int-max={keys} bframes=0 speed-preset={speed}{}",
                if live { " tune=zerolatency" } else { "" }
            ),
        ),
        ("openh264enc", format!("bitrate={bits} gop-size={keys} complexity=low")),
    ]);
    v
}

pub(crate) struct Line(pub gst::Pipeline);
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}
impl Line {
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(gst::parse::launch(text)?.downcast().map_err(|_| anyhow!("not a pipeline"))?))
    }
    pub fn part(&self, name: &str) -> Result<gst::Element> {
        self.0.by_name(name).with_context(|| format!("{name} is missing"))
    }
    pub fn source(&self) -> Result<AppSrc> {
        self.part("in")?.downcast().map_err(|_| anyhow!("not a source"))
    }
    pub fn play(&self) -> Result<()> {
        self.0.set_state(gst::State::Playing)?;
        Ok(())
    }
    /// Whether the end came within this time.
    pub fn ended(&self, wait: Duration) -> Result<bool> {
        let m = self.0.bus().context("no bus")?.timed_pop_filtered(
            ClockTime::from_nseconds(wait.as_nanos() as u64),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        );
        match m.as_ref().map(|m| m.view()) {
            None => Ok(false),
            Some(gst::MessageView::Error(e)) => Err(anyhow!("{}", e.error())),
            Some(_) => Ok(true),
        }
    }
}
pub(crate) fn source((w, h): (u32, u32), fps: u32) -> String {
    format!("appsrc name=in format=time max-bytes=0 caps=video/x-raw,format=NV12,width={w},height={h},framerate={fps}/1,interlace-mode=progressive,colorimetry=bt709 ! videoconvert n-threads=2")
}

/// Encodes one black picture. Drivers list encoders that then refuse this size, or don't work at all.
fn works(name: &str, options: &str, size: (u32, u32), fps: u32) -> bool {
    gst::ElementFactory::find(name).is_some()
        && (|| -> Result<bool> {
            let l = Line::new(&format!("{} ! {name} {options} ! fakesink", source(size, fps)))?;
            let s = l.source()?;
            l.play()?;
            let y = (size.0 * size.1) as usize;
            let mut px = vec![16u8; y * 3 / 2];
            px[y..].fill(128);
            let mut b = gst::Buffer::from_mut_slice(px);
            b.get_mut().unwrap().set_pts(ClockTime::ZERO);
            s.push_buffer(b)?;
            s.end_of_stream()?;
            l.ended(Duration::from_secs(5))
        })()
        .unwrap_or(false)
}

/// The first encoder that really works for this size, with its settings.
pub(crate) fn encoder(size: (u32, u32), fps: u32, bits: u32, live: bool) -> Result<String> {
    let (name, options) = encoders(size, fps, bits, live).into_iter().find(|(n, o)| works(n, o, size, fps)).context("No H.264 encoder works for this size. Install the package gstreamer1.0-plugins-ugly (gstreamer1-plugin-openh264 on Fedora, gst-plugins-ugly on Arch).")?;
    Ok(format!("{name} {options}"))
}

/// Held by the engine. Dropping it ends the recording, and the thread finishes the file.
pub(crate) struct Recording {
    src: AppSrc,
    pub size: (u32, u32),
    clock: Clock,
    frame: i64,
    broken: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
}
impl Drop for Recording {
    fn drop(&mut self) {
        self.stopped.store(true, Relaxed);
        let _ = self.src.end_of_stream();
    }
}

impl Recording {
    pub fn start(path: &Path, picture: (u32, u32), plan: Plan, notify: Notify) -> Result<Self> {
        let (size, fps, bits) = (plan.size(picture), plan.fps, plan.bitrate(picture));
        ensure!(size.0 >= 64 && size.1 >= 64, "the picture is too small to record");
        let encoder = encoder(size, fps, bits, false)?;
        let l = Line::new(&format!("{} ! {encoder} ! h264parse name=parse ! mp4mux fragment-duration=1000 ! filesink name=file buffer-mode=unbuffered", source(size, fps)))?;
        l.part("file")?.set_property("location", part(path));
        let src = l.source()?;
        let (last, broken, stopped) =
            (Arc::new(AtomicI64::new(-1)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let seen = last.clone();
        l.part("parse")?.static_pad("src").context("no output")?.add_probe(gst::PadProbeType::BUFFER, move |pad, i| {
            // Some encoders start counting at a thousand hours, and say so in the segment.
            let start = pad.sticky_event::<gst::event::Segment>(0);
            let time = |t: ClockTime| start.as_ref()?.segment().downcast_ref::<ClockTime>()?.to_running_time(t);
            if let Some(t) = i.buffer().and_then(|b| b.pts()).and_then(time) {
                seen.fetch_max(t.nseconds() as i64 / 100, Relaxed);
            }
            gst::PadProbeReturn::Ok
        });
        l.play()?;
        let (path, bad, end) = (path.to_owned(), broken.clone(), stopped.clone());
        std::thread::Builder::new().name("recording".into()).spawn(move || {
            let (mut told, mut ending) = (0, None);
            let r = loop {
                match l.ended(Duration::from_millis(100)) {
                    Ok(false) => {}
                    r => break r.map(|_| ()),
                }
                let secs = last.load(Relaxed) / SECOND;
                if secs > told {
                    for s in told + 1..=secs {
                        notify(RecordEvent::Seconds(s as u64));
                    }
                    told = secs;
                }
                if end.load(Relaxed) && ending.get_or_insert_with(Instant::now).elapsed() > PATIENCE {
                    break Err(anyhow!("the encoder did not finish"));
                }
            };
            bad.store(true, Relaxed);
            drop(l);
            // What was written before a problem is still good, so the file is finished either way.
            if let Err(e) = &r {
                log::error!("recording broke off: {e:#}");
            }
            let done = if last.load(Relaxed) >= 0 {
                finish(&path, r.is_err())
            } else {
                let _ = std::fs::remove_file(part(&path));
                Err(r.err().unwrap_or_else(|| anyhow!("No video arrived, so nothing was recorded.")))
            };
            notify(RecordEvent::Done(done));
        })?;
        Ok(Self { src, size, clock: Clock::default(), frame: SECOND / fps as i64, broken, stopped })
    }
    /// Draws one frame with `draw`, as NV12. If the disk or the encoder can't keep up, it leaves the frame out instead of holding up the preview.
    /// `false` once the recording broke off.
    pub fn frame(&mut self, camera: i64, draw: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<bool> {
        if self.broken.load(Relaxed) {
            return Ok(false);
        }
        let time = self.clock.at(camera, self.frame);
        if self.src.current_level_buffers() >= WAITING {
            return Ok(true);
        }
        let mut px = vec![0; (self.size.0 * self.size.1 * 3 / 2) as usize];
        draw(&mut px)?;
        let mut b = gst::Buffer::from_mut_slice(px);
        let m = b.get_mut().unwrap();
        m.set_pts(ClockTime::from_nseconds(time as u64 * 100));
        m.set_duration(ClockTime::from_nseconds(self.frame as u64 * 100));
        Ok(self.src.push_buffer(b).is_ok())
    }
}

pub(crate) fn move_to(a: &Path, b: &Path) -> std::io::Result<()> {
    std::fs::rename(a, b)
}

pub(crate) fn repack(from: &Path, to: &Path, damaged: bool) -> Result<()> {
    let l = Line::new("filesrc name=from ! qtdemux ! h264parse ! mp4mux name=mux ! filesink name=to")?;
    l.part("from")?.set_property("location", from);
    l.part("to")?.set_property("location", to);
    let n = Arc::new(AtomicI64::new(0));
    let (mux, count) = (l.part("mux")?, n.clone());
    // The demultiplexer finds the track only while it runs, so the count is taken behind it.
    mux.connect_pad_added(move |_, p| {
        if p.direction() == gst::PadDirection::Sink {
            let n = count.clone();
            p.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
                n.fetch_add(1, Relaxed);
                gst::PadProbeReturn::Ok
            });
        }
    });
    for p in mux.sink_pads() {
        let n = n.clone();
        p.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
            n.fetch_add(1, Relaxed);
            gst::PadProbeReturn::Ok
        });
    }
    l.play()?;
    let mut before = -1;
    loop {
        match l.ended(Duration::from_secs(20)) {
            Ok(true) => break,
            Ok(false) => {
                let now = n.load(Relaxed);
                ensure!(now > before, "the recording can’t be read back");
                before = now;
            }
            // A file cut off in the middle ends at the last picture that is whole.
            Err(_) if damaged && n.load(Relaxed) > 0 => {
                for p in mux.sink_pads() {
                    p.send_event(gst::event::Eos::new());
                }
                ensure!(l.ended(PATIENCE)?, "the recording can’t be completed");
                break;
            }
            Err(e) => return Err(e),
        }
    }
    ensure!(n.load(Relaxed) > 0, "the recording is empty");
    drop(l);
    // Only then may the crash-safe file go.
    std::fs::File::open(to)?.sync_all()?;
    Ok(())
}

/// Whether the file has at least its description, so something in it can be saved.
pub(crate) fn readable(f: &Path) -> bool {
    (|| -> Result<()> {
        let l = Line::new("filesrc name=from ! qtdemux ! h264parse ! fakesink name=end num-buffers=1")?;
        l.part("from")?.set_property("location", f);
        l.play()?;
        if !l.ended(Duration::from_secs(5))? {
            bail!("no picture")
        }
        Ok(())
    })()
    .is_ok()
}

/// Bytes this user may still write there.
pub fn free(folder: &Path) -> Option<u64> {
    let (p, mut s) =
        (CString::new(folder.as_os_str().as_bytes()).ok()?, unsafe { std::mem::zeroed::<libc::statvfs64>() });
    (unsafe { libc::statvfs64(p.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

/// Saves BGRA rows as a JPEG, which is much smaller than a PNG.
pub fn save_jpeg(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<()> {
    let l = Line::new(&format!("appsrc name=in format=time max-bytes=0 caps=video/x-raw,format=BGRx,width={w},height={h},framerate=1/1 ! videoconvert ! jpegenc quality=92 ! filesink name=file"))?;
    l.part("file")?.set_property("location", path);
    let s = l.source()?;
    l.play()?;
    let mut b = gst::Buffer::from_mut_slice(bgra.to_vec());
    b.get_mut().unwrap().set_pts(ClockTime::ZERO);
    s.push_buffer(b)?;
    s.end_of_stream()?;
    ensure!(l.ended(PATIENCE)?, "the picture could not be written");
    Ok(())
}
/// Saves BGRA rows as a PNG.
pub fn save_png(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<()> {
    // Opaque, so no program shows it see-through.
    let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut p = e.write_header()?;
    p.write_image_data(&rgb)?;
    Ok(p.finish()?)
}
