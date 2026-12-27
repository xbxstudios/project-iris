//! The GPU side on Linux. Every frame goes through one adjustment pass into `canvas`, and every output reads `canvas`.
//! The preview is handed to the window as a picture of exactly the size it is shown in, because the window toolkit and this
//! code can't share graphics memory on every driver.
use crate::{
    decode::{Decoder, Frame},
    glide::Place,
    gpu::{Gpu, Pass, Target},
    look::{Color, Look, Params, View, GLOW},
    record::{Plan, RecordEvent, Recording},
    stream::{Output, Streaming},
    webcam::{Feed, Watch},
};
use anyhow::{Context, Result};
use iris_camera::picture::{H, LEN, W};
use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};
use wgpu::TextureFormat::{Bgra8Unorm, R8Unorm, Rg8Unorm};

/// A small picture without adjustments, for the framing control. RGBA rows, top first.
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The window stretches the blurred copy without the graphics card, so it gets a new one only this often.
const GLOW_EVERY: Duration = Duration::from_millis(200);

/// What the window has to change. Pictures are BGRA rows, top first.
pub enum Preview {
    Place(Place),
    Picture {
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
    /// The dark, blurred copy behind the picture, to be stretched over the preview section.
    Glow {
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
    Show(bool),
}
/// The window's side of the preview. Called from any thread.
pub type Screen = Box<dyn Fn(Preview) + Send>;

struct Source {
    planes: [Target; 2],
    size: (u32, u32),
    color: Color,
}
/// Separate brightness and color planes, as video wants them.
type Planes = [Target; 2];

struct Inner {
    gpu: Gpu,
    source: Option<Source>,
    canvas: Option<Target>,
    thumb: Option<Target>,
    look: Look,
    turned: i32,
    screen: Option<Screen>,
    place: Option<Place>,
    shown: Option<Target>,
    glow: Option<(Target, Instant)>,
    visible: bool,
    told: bool,
    feed: Feed,
    webcam: Option<Planes>,
    recording: Option<(Recording, Planes)>,
    streaming: Streaming,
    streamed: Option<Planes>,
}
pub struct Engine(Mutex<Inner>, Mutex<Watch>);

fn planes(gpu: &Gpu, (w, h): (u32, u32)) -> Planes {
    [gpu.target((w, h), R8Unorm, 0), gpu.target((w.div_ceil(2), h.div_ceil(2)), Rg8Unorm, 0)]
}

/// Draws the picture as separate planes, centered on black when the shapes differ.
fn split(gpu: &Gpu, c: &Target, to: &Planes) {
    let (tw, th) = (to[0].size.0 as f32, to[0].size.1 as f32);
    let k = (tw / c.size.0 as f32).min(th / c.size.1 as f32);
    // Even sizes and positions, so both planes line up.
    let even = |v: f32| (v / 2.0).round() * 2.0;
    let (w, h) = (even(c.size.0 as f32 * k), even(c.size.1 as f32 * k));
    let (x, y) = (even((tw - w) / 2.0), even((th - h) / 2.0));
    gpu.paint(Pass::Luma, c, &to[0], [x, y, w, h], 16.0 / 255.0);
    gpu.paint(Pass::Color, c, &to[1], [x / 2.0, y / 2.0, w / 2.0, h / 2.0], 128.0 / 255.0);
}

impl Inner {
    fn params(&self, s: &Source, v: &View, l: &Look, out: (u32, u32), taps: u32) -> Params {
        Params::new(s.size, s.size, s.color, v, l, out, taps)
    }

    /// Runs the adjustment pass and refreshes the preview.
    fn compose(&mut self) -> Result<()> {
        let Some(s) = &self.source else { return Ok(()) };
        let v = View::new(s.size.0, s.size.1, self.turned, &self.look);
        let size = (v.width, v.height);
        // Smaller copies keep a 4K picture clean in a small window.
        if self.canvas.as_ref().map(|c| c.size) != Some(size) {
            self.canvas = Some(self.gpu.target(size, Bgra8Unorm, 4));
        }
        self.gpu.develop(&s.planes, self.canvas.as_ref().unwrap(), &self.params(s, &v, &self.look, size, 1));
        let shown = self.present();
        self.webcam()?;
        shown
    }

    /// Hands the picture to the virtual webcam, centered on black when its shape differs from 16:9.
    fn webcam(&mut self) -> Result<()> {
        if !self.feed.wanted() {
            return Ok(());
        }
        let Some(c) = &self.canvas else { return Ok(()) };
        let to = self.webcam.get_or_insert_with(|| planes(&self.gpu, (W as u32, H as u32)));
        split(&self.gpu, c, to);
        let mut nv12 = vec![0; LEN];
        self.gpu.read(&[&to[0], &to[1]], &mut nv12)?;
        self.feed.write(nv12);
        Ok(())
    }

    /// Adds the finished picture to the recording. Its size stays the one it started with.
    fn record(&mut self, time: i64) -> Result<()> {
        let (Some((r, to)), Some(c)) = (&mut self.recording, &self.canvas) else { return Ok(()) };
        let going = r.frame(time, |out| {
            split(&self.gpu, c, to);
            self.gpu.read(&[&to[0], &to[1]], out)
        });
        if !matches!(going, Ok(true)) {
            self.recording = None;
        }
        going.map(|_| ())
    }

    /// Hands the finished picture to the OBS feed, while somebody watches it.
    fn stream(&mut self, time: i64) -> Result<()> {
        let Some(c) = &self.canvas else { return Ok(()) };
        let (gpu, to) = (&self.gpu, &mut self.streamed);
        self.streaming.frame(c.size, time, |size, out| {
            if to.as_ref().map(|p| p[0].size) != Some(size) {
                *to = Some(planes(gpu, size));
            }
            let to = to.as_ref().unwrap();
            split(gpu, c, to);
            gpu.read(&[&to[0], &to[1]], out)
        })
    }

    /// Draws the canvas at the size it is shown, but never larger than it is.
    fn present(&mut self) -> Result<()> {
        let Some(screen) = &self.screen else { return Ok(()) };
        if self.visible {
            let (Some(c), Some(p)) = (&self.canvas, &self.place) else { return Ok(()) };
            let k = (c.size.0 as f32 / p.w).min(c.size.1 as f32 / p.h).min(1.0);
            let size = (((p.w * k).round() as u32).max(1), ((p.h * k).round() as u32).max(1));
            if self.shown.as_ref().map(|t| t.size) != Some(size) {
                self.shown = Some(self.gpu.target(size, Bgra8Unorm, 0));
            }
            let to = self.shown.as_ref().unwrap();
            self.gpu.paint(Pass::Show, c, to, [0.0, 0.0, size.0 as f32, size.1 as f32], 0.0);
            if !self.told || self.glow.as_ref().is_none_or(|g| g.1.elapsed() >= GLOW_EVERY) {
                let to = self.glow.take().map_or_else(|| self.gpu.target(GLOW, Bgra8Unorm, 0), |g| g.0);
                self.gpu.paint(Pass::Glow, c, &to, [0.0, 0.0, GLOW.0 as f32, GLOW.1 as f32], 0.0);
                screen(Preview::Glow { width: GLOW.0, height: GLOW.1, bgra: self.pixels(&to)? });
                self.glow = Some((to, Instant::now()));
            }
            screen(Preview::Picture { width: size.0, height: size.1, bgra: self.pixels(to)? });
        }
        if self.visible != self.told {
            self.told = self.visible;
            screen(Preview::Show(self.visible));
        }
        Ok(())
    }
    fn pixels(&self, t: &Target) -> Result<Vec<u8>> {
        let mut v = vec![0; t.size.0 as usize * t.size.1 as usize * 4];
        self.gpu.read(&[t], &mut v)?;
        Ok(v)
    }
}

impl Engine {
    /// `screen: None` renders without a window, for tests.
    pub fn new(screen: Option<Screen>) -> Result<Self> {
        Ok(Self(
            Mutex::new(Inner {
                gpu: Gpu::new()?,
                source: None,
                canvas: None,
                thumb: None,
                look: Look::default(),
                turned: 0,
                screen,
                place: None,
                shown: None,
                glow: None,
                visible: false,
                told: false,
                feed: Feed::default(),
                webcam: None,
                recording: None,
                streaming: Streaming::default(),
                streamed: None,
            }),
            Default::default(),
        ))
    }
    pub(crate) fn decoder(&self) -> Result<Decoder> {
        Decoder::new()
    }

    /// Takes a decoded picture. `time` is the camera's, in 100 ns.
    pub(crate) fn frame(&self, f: &Frame, turned: i32, time: i64) -> Result<()> {
        let i = &mut *self.0.lock().unwrap();
        let size = (f.width, f.height);
        if i.source.as_ref().map(|s| s.size) != Some(size) {
            i.source = Some(Source { planes: planes(&i.gpu, size), size, color: f.color });
        }
        let s = i.source.as_mut().unwrap();
        s.color = f.color;
        for (t, (data, stride)) in s.planes.iter().zip(f.planes) {
            i.gpu.upload(t, data, stride);
        }
        i.turned = turned;
        i.compose()?;
        // A broken recording must not take the live picture with it. Its thread reports the end.
        if let Err(e) = i.record(time) {
            log::error!("recording: {e:#}");
        }
        if let Err(e) = i.stream(time) {
            log::error!("OBS feed: {e:#}");
        }
        Ok(())
    }

    /// Changes the picture settings and shows them at once, even while no new frames arrive.
    pub fn set_look(&self, l: Look) -> Result<()> {
        let mut i = self.0.lock().unwrap();
        i.look = l;
        i.compose()
    }
    pub fn place(&self, p: Place) -> Result<()> {
        if !(p.w >= 1.0 && p.h >= 1.0 && p.w <= 16384.0 && p.h <= 16384.0 && p.x.is_finite() && p.y.is_finite()) {
            return Ok(());
        }
        let mut i = self.0.lock().unwrap();
        i.place = Some(p);
        if let Some(s) = &i.screen {
            s(Preview::Place(p));
        }
        i.present()
    }
    pub fn show(&self, on: bool) -> Result<()> {
        let mut i = self.0.lock().unwrap();
        i.visible = on;
        i.present()
    }
    /// Whether the webcam shows the phone or its placeholder.
    pub fn set_webcam(&self, live: bool) {
        let mut i = self.0.lock().unwrap();
        if i.feed.live != live {
            i.feed.set_live(live);
            if live {
                let _ = i.webcam();
            }
        }
    }
    /// Call a few times per second. Keeps the webcam supplied and tells whether another app is using it.
    pub fn webcam_beat(&self) -> bool {
        // Looking for the camera and its users takes a moment, and must not hold up the video.
        let seen = self.1.lock().unwrap().look();
        self.0.lock().unwrap().feed.beat(seen)
    }
    /// Forgets the last picture, so a new phone never starts on somebody else's.
    pub fn clear(&self) {
        let mut i = self.0.lock().unwrap();
        i.source = None;
        i.visible = false;
        let _ = i.present();
        i.canvas = None;
    }
    /// Size of the finished picture.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.0.lock().unwrap().canvas.as_ref().map(|c| c.size)
    }

    /// Records the finished picture from the next frame on. `notify` runs on the recording's own thread.
    pub fn start_recording(
        &self,
        path: &Path,
        plan: Plan,
        notify: impl Fn(RecordEvent) + Send + 'static,
    ) -> Result<()> {
        let size = self.size().context("There is no picture to record.")?;
        // Opening the encoder takes a while. The live picture goes on meanwhile.
        let r = Recording::start(path, size, plan, Box::new(notify))?;
        let mut i = self.0.lock().unwrap();
        let to = planes(&i.gpu, r.size);
        i.recording = Some((r, to));
        Ok(())
    }
    /// The file is complete once `RecordEvent::Done` arrives.
    pub fn stop_recording(&self) {
        let r = self.0.lock().unwrap().recording.take();
        drop(r)
    }

    /// Hands every finished picture to `output` as H.264, until this is called with `None`. The encoder follows the picture's size.
    pub fn set_stream(&self, output: Option<Output>) {
        let old = {
            let mut i = self.0.lock().unwrap();
            std::mem::replace(&mut i.streaming, Streaming::to(output))
        };
        drop(old)
    }
    /// The next picture in the stream will be a full one, for somebody who just started watching.
    pub fn refresh_stream(&self) {
        self.0.lock().unwrap().streaming.refresh()
    }

    pub fn thumb(&self) -> Result<Option<Thumb>> {
        let mut i = self.0.lock().unwrap();
        let Some(s) = &i.source else { return Ok(None) };
        let plain = Look { turns: i.look.turns, ..Default::default() };
        let v = View::new(s.size.0, s.size.1, i.turned, &plain);
        let k = 240.0 / v.width.max(v.height) as f32;
        let size = (((v.width as f32 * k) as u32).max(2), ((v.height as f32 * k) as u32).max(2));
        if i.thumb.as_ref().map(|t| t.size) != Some(size) {
            i.thumb = Some(i.gpu.target(size, Bgra8Unorm, 0));
        }
        let (s, t) = (i.source.as_ref().unwrap(), i.thumb.as_ref().unwrap());
        i.gpu.develop(&s.planes, t, &i.params(s, &v, &plain, size, 4));
        let mut rgba = i.pixels(t)?;
        for p in rgba.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Ok(Some(Thumb { width: size.0, height: size.1, rgba }))
    }

    /// The finished picture as BGRA rows.
    pub fn snapshot(&self) -> Result<Option<(u32, u32, Vec<u8>)>> {
        let i = self.0.lock().unwrap();
        let Some(c) = &i.canvas else { return Ok(None) };
        Ok(Some((c.size.0, c.size.1, i.pixels(c)?)))
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
