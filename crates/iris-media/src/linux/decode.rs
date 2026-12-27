//! H.264 to NV12 pictures through GStreamer: the graphics card's decoder if it works, otherwise one that runs on the processor.
use crate::look::Color;
use anyhow::{anyhow, bail, Context, Result};
use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSrc};
use gstreamer_video::{prelude::*, VideoColorMatrix, VideoColorRange, VideoFrameRef, VideoInfo};
use std::time::{Duration, Instant};

pub fn thread_init() {}
/// Whether this error can't be repaired by the next keyframe.
pub fn lost(e: &anyhow::Error) -> bool {
    e.is::<wgpu::PollError>() || e.is::<Unusable>()
}

/// A decoded picture: the brightness and the color plane, each with its row length in bytes.
pub struct Frame<'a> {
    pub planes: [(&'a [u8], u32); 2],
    pub width: u32,
    pub height: u32,
    pub color: Color,
}

/// Best first. Those for hardware exist only where the hardware does.
const DECODERS: [(&str, &str); 6] = [
    ("vah264dec", ""),
    ("nvh264dec", ""),
    ("v4l2slh264dec", ""),
    ("vaapih264dec", "low-latency=true"),
    // Splitting a picture between processor cores adds no delay. Decoding several pictures at once would.
    ("avdec_h264", "thread-type=slice max-threads=4"),
    ("openh264dec", ""),
];
/// Longer than any decoder needs for one picture, and short enough to go unnoticed.
const PATIENCE: Duration = Duration::from_millis(40);
/// So many pictures without a result mean the decoder is broken, not the stream.
const SILENT: usize = 30;

#[derive(Debug)]
struct Unusable;
impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("No H.264 decoder works. Install the package gstreamer1.0-libav (gstreamer1-plugin-libav on Fedora, gst-libav on Arch).")
    }
}
impl std::error::Error for Unusable {}

struct Line {
    pipe: gst::Pipeline,
    src: AppSrc,
    sink: AppSink,
}
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.pipe.set_state(gst::State::Null);
    }
}
impl Line {
    fn open(name: &str, options: &str) -> Result<Self> {
        let text = format!("appsrc name=in is-live=true format=time max-bytes=0 caps=video/x-h264,stream-format=byte-stream,alignment=au ! h264parse ! {name} {options} ! videoconvert n-threads=2 ! video/x-raw,format=NV12 ! appsink name=out sync=false max-buffers=8");
        let pipe = gst::parse::launch(&text)?.downcast::<gst::Pipeline>().map_err(|_| anyhow!("not a pipeline"))?;
        let get = |n| pipe.by_name(n).context("a part of the decoder is missing");
        let (src, sink) = (get("in")?.downcast().unwrap(), get("out")?.downcast().unwrap());
        let l = Self { pipe, src, sink };
        l.pipe.set_state(gst::State::Playing)?;
        Ok(l)
    }
    fn problem(&self) -> Option<String> {
        self.pipe.bus()?.pop_filtered(&[gst::MessageType::Error]).and_then(|m| {
            if let gst::MessageView::Error(e) = m.view() {
                Some(e.error().to_string())
            } else {
                None
            }
        })
    }
}

pub struct Decoder {
    line: Option<Line>,
    at: usize,
    n: u64,
    /// Whether the decoder in use ever gave a picture. One that never did is replaced by the next.
    works: bool,
    /// Pictures on their way, and how many the decoder keeps back on purpose.
    waiting: usize,
    kept: usize,
}

impl Decoder {
    pub fn new() -> Result<Self> {
        let mut d = Self { line: None, at: 0, n: 0, works: false, waiting: 0, kept: 0 };
        d.open()?;
        Ok(d)
    }
    fn open(&mut self) -> Result<()> {
        self.line = None;
        (self.works, self.waiting, self.kept) = (false, 0, 0);
        while let Some((name, options)) = DECODERS.get(self.at) {
            if gst::ElementFactory::find(name).is_some() {
                if let Ok(l) = Line::open(name, options) {
                    self.line = Some(l);
                    return Ok(());
                }
            }
            self.at += 1;
        }
        bail!(Unusable)
    }

    fn next(&self) -> Option<usize> {
        (self.at + 1..DECODERS.len()).find(|i| gst::ElementFactory::find(DECODERS[*i].0).is_some())
    }

    /// Feeds one access unit and hands over every picture that comes out.
    pub fn feed(&mut self, data: &[u8], mut each: impl FnMut(Frame) -> Result<()>) -> Result<()> {
        let l = self.line.as_ref().ok_or(Unusable)?;
        let mut b = gst::Buffer::from_slice(data.to_vec());
        b.get_mut().unwrap().set_pts(gst::ClockTime::from_nseconds(self.n * 16_666_667));
        self.n += 1;
        let pushed = l.src.push_buffer(b);
        self.waiting += 1;
        let until = Instant::now() + PATIENCE;
        let mut problem = None;
        while pushed.is_ok() {
            // Waits only for a picture that is due.
            let wait = if self.waiting > self.kept {
                until.saturating_duration_since(Instant::now()).min(Duration::from_millis(5))
            } else {
                Duration::ZERO
            };
            if let Some(s) = l.sink.try_pull_sample(gst::ClockTime::from_nseconds(wait.as_nanos() as u64)) {
                self.waiting = self.waiting.saturating_sub(1);
                self.works = true;
                let info = VideoInfo::from_caps(s.caps().context("a picture without a format")?)?;
                let f = VideoFrameRef::from_buffer_ref_readable(s.buffer().context("a picture without data")?, &info)?;
                let c = info.colorimetry();
                let color = Color {
                    bt601: c.matrix() == VideoColorMatrix::Bt601,
                    full_range: c.range() == VideoColorRange::Range0_255,
                };
                each(Frame {
                    planes: [
                        (f.plane_data(0)?, f.plane_stride()[0] as u32),
                        (f.plane_data(1)?, f.plane_stride()[1] as u32),
                    ],
                    width: f.width(),
                    height: f.height(),
                    color,
                })?;
                continue;
            }
            problem = l.problem();
            if problem.is_some() || self.waiting <= self.kept {
                break;
            }
            // Damaged data gives no picture, and some decoders are a picture behind. Neither may slow down the next one.
            if Instant::now() >= until {
                self.kept = self.waiting;
                if !self.works && self.waiting > SILENT && self.next().is_some() {
                    problem = Some("it gives no pictures".into());
                }
                break;
            }
        }
        self.kept = self.kept.min(self.waiting);
        if let Some(p) = problem.or_else(|| pushed.is_err().then(|| l.problem().unwrap_or_else(|| "it stopped".into())))
        {
            if !self.works {
                if let Some(n) = self.next() {
                    self.at = n;
                }
            }
            let name = DECODERS.get(self.at).map_or("", |d| d.0);
            self.open()?;
            bail!("the decoder failed, going on with {name}: {p}");
        }
        Ok(())
    }
}
