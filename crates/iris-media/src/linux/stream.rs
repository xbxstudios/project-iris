//! The finished picture as live H.264, for the OBS feed. Same behavior as ../windows/stream.rs, with an encoder from GStreamer.
use crate::{
    record::{encoder, source, Line, SOFTWARE},
    recording::{bitrate, Clock, SECOND},
};
use anyhow::{anyhow, ensure, Result};
use gstreamer::{self as gst, prelude::*, ClockTime};
use gstreamer_app::{AppSink, AppSinkCallbacks, AppSrc};
use std::{
    sync::{
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

/// Gets each picture: whether it is a full one, its time in microseconds, and its H.264 with start codes.
/// Full pictures start with their parameter sets. Runs on the encoder's thread.
pub type Output = Arc<dyn Fn(bool, i64, &[u8]) + Send + Sync>;

/// What the encoder is told. Slower cameras work too, because every picture has its own time.
const FPS: u32 = 60;
/// Pictures that may wait for the encoder. More would only add delay.
const WAITING: u64 = 3;
/// Dragging the crop changes the size many times per second, and finding a new encoder takes a moment.
const SETTLE: Duration = Duration::from_millis(300);
const RETRY: Duration = Duration::from_secs(5);

/// The engine's side: opens an encoder that fits the picture, in the background, and replaces it when the size changes.
/// Until the new one is ready the old one goes on, with black bars.
#[derive(Default)]
pub(crate) struct Streaming {
    out: Option<Output>,
    clock: Clock,
    now: Option<Stream>,
    opening: Option<Receiver<Result<Stream>>>,
    wrong: Option<((u32, u32), Instant)>,
    retry: Option<Instant>,
}

impl Streaming {
    pub fn to(out: Option<Output>) -> Self {
        Self { out, ..Default::default() }
    }
    pub fn refresh(&self) {
        if let Some(s) = &self.now {
            s.refresh();
        }
    }

    pub fn frame(
        &mut self,
        picture: (u32, u32),
        camera: i64,
        draw: impl FnOnce((u32, u32), &mut [u8]) -> Result<()>,
    ) -> Result<()> {
        let Some(out) = &self.out else { return Ok(()) };
        let time = self.clock.at(camera, SECOND / FPS as i64);
        let mut failed = None;
        match self.opening.as_ref().map(|o| o.try_recv()) {
            // The old encoder ends before the new one gets its first picture, so theirs never mix.
            Some(Ok(Ok(s))) => (self.now, self.opening) = (Some(s), None),
            Some(Ok(Err(e))) => failed = Some(e),
            Some(Err(TryRecvError::Disconnected)) => failed = Some(anyhow!("the encoder could not be opened")),
            _ => {}
        }
        if failed.is_some() {
            (self.opening, self.retry) = (None, Some(Instant::now()));
        }
        let size = (picture.0 & !1, picture.1 & !1);
        if self.now.as_ref().is_some_and(|s| s.size == size) {
            self.wrong = None;
        } else if self.opening.is_none() && self.retry.is_none_or(|t| t.elapsed() > RETRY) {
            let since = match self.wrong {
                Some((s, t)) if s == size => t,
                _ => {
                    let t = Instant::now();
                    self.wrong = Some((size, t));
                    t
                }
            };
            if self.now.is_none() || since.elapsed() > SETTLE {
                let ((tx, rx), out, software) = (channel(), out.clone(), cfg!(test) && SOFTWARE.get());
                std::thread::Builder::new().name("feed".into()).spawn(move || {
                    SOFTWARE.set(software);
                    let _ = tx.send(Stream::open(size, out));
                })?;
                (self.opening, self.retry) = (Some(rx), None);
            }
        }
        if let Some(s) = &self.now {
            if let Err(e) = s.push(time, draw) {
                (self.now, self.retry) = (None, Some(Instant::now()));
                return Err(e);
            }
        }
        failed.map_or(Ok(()), Err)
    }
}

struct Stream {
    line: Line,
    src: AppSrc,
    sink: AppSink,
    size: (u32, u32),
}
impl Stream {
    fn open(size: (u32, u32), out: Output) -> Result<Self> {
        ensure!(size.0 >= 64 && size.1 >= 64, "the picture is too small for a video");
        let line = Line::new(&format!("{} ! {} ! h264parse config-interval=-1 ! video/x-h264,stream-format=byte-stream,alignment=au ! appsink name=out sync=false", source(size, FPS), encoder(size, FPS, bitrate(size, FPS), true)?))?;
        let (src, sink) = (line.source()?, line.part("out")?.downcast::<AppSink>().map_err(|_| anyhow!("not a sink"))?);
        sink.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |s| {
                    let s = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    // Some encoders start counting at a thousand hours, and say so in the segment.
                    let time =
                        |b: &gst::BufferRef| s.segment()?.downcast_ref::<gst::ClockTime>()?.to_running_time(b.pts()?);
                    if let Some((b, t)) = s.buffer().and_then(|b| Some((b, time(b)?))) {
                        let data = b.map_readable().map_err(|_| gst::FlowError::Error)?;
                        out(!b.flags().contains(gst::BufferFlags::DELTA_UNIT), t.useconds() as i64, &data);
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        line.play()?;
        Ok(Self { line, src, sink, size })
    }
    /// Asks the encoder for a full picture.
    fn refresh(&self) {
        self.sink.send_event(gstreamer_video::UpstreamForceKeyUnitEvent::builder().all_headers(true).build());
    }
    fn push(&self, time: i64, draw: impl FnOnce((u32, u32), &mut [u8]) -> Result<()>) -> Result<()> {
        self.line.ended(Duration::ZERO)?;
        // Leaving out a picture that isn't encoded yet does no harm.
        if self.src.current_level_buffers() >= WAITING {
            return Ok(());
        }
        let mut px = vec![0; (self.size.0 * self.size.1 * 3 / 2) as usize];
        draw(self.size, &mut px)?;
        let mut b = gst::Buffer::from_mut_slice(px);
        let m = b.get_mut().unwrap();
        m.set_pts(ClockTime::from_nseconds(time as u64 * 100));
        m.set_duration(ClockTime::from_nseconds(1_000_000_000 / FPS as u64));
        self.src.push_buffer(b)?;
        Ok(())
    }
}
