//! The finished picture as live H.264, for the OBS feed. The engine draws each frame into an NV12 texture and a thread of
//! its own drives the encoder directly, because Windows' file writer would hold pictures back for up to a second.
use crate::{
    record::{drawn, textures, video},
    recording::{bitrate, Clock, SECOND},
};
use anyhow::{bail, ensure, Context, Result};
use std::{
    mem::ManuallyDrop,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D},
    Media::MediaFoundation::*,
    System::{
        Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED},
        Variant::VARIANT,
    },
};
use windows_core::{Interface, GUID};

/// Gets each picture: whether it is a full one, its time in microseconds, and its H.264 with start codes.
/// Full pictures start with their parameter sets. Runs on the encoder's thread.
pub type Output = Arc<dyn Fn(bool, i64, &[u8]) + Send + Sync>;

/// What the encoder is told. Slower cameras work too, because every picture has its own time.
const FPS: u32 = 60;
/// Pictures between two full ones, for encoders that can't make one on request.
const GOP: u32 = 60;
/// Dragging the crop changes the size many times per second, and a new encoder takes about 0.4 s to open.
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
            s.signals.fresh.store(true, Relaxed);
        }
    }

    pub fn frame(
        &mut self,
        dev: &ID3D11Device,
        picture: (u32, u32),
        camera: i64,
        draw: impl FnOnce(&ID3D11Texture2D, u32, (u32, u32)) -> Result<()>,
    ) -> Result<()> {
        let Some(out) = &self.out else { return Ok(()) };
        let time = self.clock.at(camera, SECOND / FPS as i64);
        let mut failed = None;
        match self.opening.as_ref().map(|o| o.try_recv()) {
            Some(Ok(Ok(s))) => (self.now, self.opening) = (Some(s), None),
            Some(Ok(Err(e))) => failed = Some(e),
            Some(Err(TryRecvError::Disconnected)) => failed = Some(anyhow::anyhow!("the encoder could not be opened")),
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
                let ((tx, rx), dev, out, software) =
                    (channel(), dev.clone(), out.clone(), cfg!(test) && crate::record::SOFTWARE.get());
                std::thread::Builder::new()
                    .name("feed".into())
                    .spawn(move || Stream::run(&dev, size, software, out, tx))?;
                (self.opening, self.retry) = (Some(rx), None);
            }
        }
        if let Some(s) = &self.now {
            let sample = drawn(&s.frames, s.size, time, SECOND / FPS as i64, |t, i| draw(t, i, s.size))?;
            // A full queue means the encoder can't keep up. Leaving out a picture that isn't encoded yet does no harm.
            if let Some(sample) = sample {
                if let Err(TrySendError::Disconnected(_)) = s.tx.try_send(Job(sample)) {
                    (self.now, self.retry) = (None, Some(Instant::now()));
                }
            }
        }
        failed.map_or(Ok(()), Err)
    }
}

struct Job(IMFSample);
unsafe impl Send for Job {}
/// `ended` keeps a replaced encoder's last pictures from mixing with the new one's.
#[derive(Default)]
struct Signals {
    fresh: AtomicBool,
    ended: AtomicBool,
}
/// Dropping it ends the encoder's thread.
struct Stream {
    tx: SyncSender<Job>,
    frames: IMFVideoSampleAllocatorEx,
    size: (u32, u32),
    signals: Arc<Signals>,
    _manager: IMFDXGIDeviceManager,
}
unsafe impl Send for Stream {}
impl Drop for Stream {
    fn drop(&mut self) {
        self.signals.ended.store(true, Relaxed)
    }
}

impl Stream {
    /// The encoder's whole life, on its own thread. Reports through `opened` once it is ready, or why it is not.
    fn run(
        dev: &ID3D11Device,
        size: (u32, u32),
        software: bool,
        out: Output,
        opened: std::sync::mpsc::Sender<Result<Stream>>,
    ) {
        let open = || -> Result<_> {
            ensure!(size.0 >= 64 && size.1 >= 64, "the picture is too small for a video");
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let (mut token, mut m) = (0, None);
                MFCreateDXGIDeviceManager(&mut token, &mut m)?;
                let m = m.unwrap();
                m.ResetDevice(dev, token)?;
                let raw = video(&MFVideoFormat_NV12, size, FPS)?;
                Ok((Encoder::open(&m, &raw, size, software)?, textures(&m, &raw)?, m))
            }
        };
        let (mut encoder, frames, _manager) = match open() {
            Ok(v) => v,
            Err(e) => {
                let _ = opened.send(Err(e));
                return;
            }
        };
        let ((tx, rx), signals) = (sync_channel(3), Arc::new(Signals::default()));
        // Not wanted anymore: then `tx` is dropped with the message and the loop below ends at once.
        let _ = opened.send(Ok(Stream { tx, frames, size, signals: signals.clone(), _manager }));
        if let Err(e) = encoder.run(rx, &signals, &out) {
            log::error!("OBS feed encoder: {e:#}");
        }
    }
}

struct Encoder {
    t: IMFTransform,
    api: Option<ICodecAPI>,
    ids: (u32, u32),
    size: (u32, u32),
    /// Hardware encoders say through events when they want or have something. Windows' own one answers directly.
    events: Option<IMFMediaEventGenerator>,
    /// Whether it reads textures. Otherwise pictures are copied to normal memory first.
    gpu: bool,
}
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            let _ = self.t.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            if let Ok(s) = self.t.cast::<IMFShutdown>() {
                let _ = s.Shutdown();
            }
        }
    }
}

fn encoders(flags: MFT_ENUM_FLAG) -> Result<Vec<IMFActivate>> {
    let kind = |k: GUID| MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: k };
    unsafe {
        let (mut p, mut n) = (null_mut(), 0);
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags | MFT_ENUM_FLAG_SORTANDFILTER,
            Some(&kind(MFVideoFormat_NV12)),
            Some(&kind(MFVideoFormat_H264)),
            &mut p,
            &mut n,
        )?;
        if p.is_null() {
            return Ok(vec![]);
        }
        let all = std::slice::from_raw_parts_mut(p, n as usize).iter_mut().filter_map(|a| a.take()).collect();
        CoTaskMemFree(Some(p as _));
        Ok(all)
    }
}

impl Encoder {
    fn open(m: &IMFDXGIDeviceManager, raw: &IMFMediaType, size: (u32, u32), software: bool) -> Result<Self> {
        // The first one may belong to another graphics card and refuse this one's textures.
        let hardware = if software { vec![] } else { encoders(MFT_ENUM_FLAG_HARDWARE).unwrap_or_default() };
        if let Some(e) = hardware.iter().find_map(|a| {
            let e = Self::set_up(a, true, m, raw, size);
            e.map_err(|e| log::warn!("OBS feed: a hardware encoder refused: {e:#}")).ok()
        }) {
            return Ok(e);
        }
        // Windows' own one is slower but always there.
        let mut last = None;
        for a in encoders(MFT_ENUM_FLAG_SYNCMFT)? {
            match Self::set_up(&a, false, m, raw, size) {
                Ok(e) => return Ok(e),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| anyhow::anyhow!("Windows has no H.264 encoder installed")))
            .context("Windows can't encode video of this size")
    }

    fn set_up(
        a: &IMFActivate,
        hardware: bool,
        m: &IMFDXGIDeviceManager,
        raw: &IMFMediaType,
        size: (u32, u32),
    ) -> Result<Self> {
        unsafe {
            let t: IMFTransform = a.ActivateObject()?;
            // From here on, dropping `e` also shuts the encoder down.
            let mut e = Self { api: t.cast().ok(), t, ids: (0, 0), size, events: None, gpu: false };
            let about = e.t.GetAttributes().ok();
            let says = |k: &GUID| about.as_ref().is_some_and(|a| a.GetUINT32(k).is_ok_and(|v| v != 0));
            if says(&MF_TRANSFORM_ASYNC) {
                about.as_ref().unwrap().SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                e.events = Some(e.t.cast()?);
            }
            if hardware && says(&MF_SA_D3D11_AWARE) {
                e.t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, m.as_raw() as usize)?;
                e.gpu = true;
            }
            let (mut i, mut o) = ([0], [0]);
            // Encoders with fixed streams don't implement this. Theirs are both 0.
            if e.t.GetStreamIDs(&mut i, &mut o).is_ok() {
                e.ids = (i[0], o[0]);
            }
            let rate = bitrate(size, FPS);
            // Wishes. An encoder that doesn't know one works without it.
            e.set(&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_CBR.0 as u32).into());
            e.set(&CODECAPI_AVEncCommonMeanBitRate, rate.into());
            e.set(&CODECAPI_AVLowLatencyMode, true.into());
            e.set(&CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
            e.set(&CODECAPI_AVEncMPVGOPSize, GOP.into());
            let out = video(&MFVideoFormat_H264, size, FPS)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, rate)?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            e.t.SetOutputType(e.ids.1, &out, 0)?;
            e.t.SetInputType(e.ids.0, raw, 0)?;
            e.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            e.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(e)
        }
    }
    fn set(&self, key: &GUID, v: VARIANT) {
        if let Some(a) = &self.api {
            let _ = unsafe { a.SetValue(key, &v) };
        }
    }

    /// Encodes until the engine lets go of its end.
    fn run(&mut self, rx: Receiver<Job>, signals: &Signals, out: &Output) -> Result<()> {
        let Some(events) = self.events.clone() else {
            for j in rx {
                if signals.ended.load(Relaxed) {
                    break;
                }
                self.push(&j.0, &signals.fresh)?;
                while self.pull(out)? {}
            }
            return Ok(());
        };
        // How many pictures it asked for, how many are inside, and when it last said something.
        let (mut wanted, mut inside, mut heard) = (0u32, 0u32, Instant::now());
        while !signals.ended.load(Relaxed) {
            match unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(e) => {
                    heard = Instant::now();
                    unsafe {
                        e.GetStatus()?.ok()?;
                    }
                    let kind = MF_EVENT_TYPE(unsafe { e.GetType()? } as i32);
                    if kind == METransformNeedInput {
                        wanted += 1;
                    }
                    if kind == METransformHaveOutput {
                        self.pull(out)?;
                        inside = inside.saturating_sub(1);
                    }
                    continue;
                }
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => {}
                Err(e) => return Err(e.into()),
            }
            if wanted == 0 {
                if heard.elapsed() > Duration::from_secs(3) {
                    bail!("it stopped answering")
                }
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            // Looks for the result every millisecond while one is due, and only waits for the camera otherwise.
            let wait = if inside == 0 {
                Duration::from_secs(60)
            } else if heard.elapsed() < Duration::from_millis(200) {
                Duration::from_millis(1)
            } else {
                Duration::from_millis(15)
            };
            match rx.recv_timeout(wait) {
                Ok(j) => {
                    self.push(&j.0, &signals.fresh)?;
                    wanted -= 1;
                    inside += 1;
                    heard = Instant::now();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Ok(())
    }

    fn push(&self, s: &IMFSample, fresh: &AtomicBool) -> Result<()> {
        if fresh.swap(false, Relaxed) {
            self.set(&CODECAPI_AVEncVideoForceKeyFrame, 1u32.into());
        }
        unsafe {
            if self.gpu {
                return Ok(self.t.ProcessInput(self.ids.0, s, 0)?);
            }
            let n = self.size.0 * self.size.1 * 3 / 2;
            let b = MFCreateMemoryBuffer(n)?;
            let mut p = null_mut();
            b.Lock(&mut p, None, None)?;
            let copied = s
                .GetBufferByIndex(0)?
                .cast::<IMF2DBuffer>()
                .and_then(|x| x.ContiguousCopyTo(std::slice::from_raw_parts_mut(p, n as usize)));
            b.Unlock()?;
            copied?;
            b.SetCurrentLength(n)?;
            let m = MFCreateSample()?;
            m.AddBuffer(&b)?;
            m.SetSampleTime(s.GetSampleTime()?)?;
            m.SetSampleDuration(s.GetSampleDuration()?)?;
            Ok(self.t.ProcessInput(self.ids.0, &m, 0)?)
        }
    }

    /// Hands over one finished picture. `false` when there is none.
    fn pull(&self, out: &Output) -> Result<bool> {
        unsafe {
            loop {
                let info = self.t.GetOutputStreamInfo(self.ids.1)?;
                let own = info.dwFlags
                    & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32
                    != 0;
                let room = if own {
                    None
                } else {
                    let s = MFCreateSample()?;
                    s.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(self.size.0 * self.size.1 * 3 / 2))?)?;
                    Some(s)
                };
                let mut o = [MFT_OUTPUT_DATA_BUFFER {
                    dwStreamID: self.ids.1,
                    pSample: ManuallyDrop::new(room),
                    ..Default::default()
                }];
                let r = self.t.ProcessOutput(0, &mut o, &mut 0);
                let [o] = o;
                let sample = ManuallyDrop::into_inner(o.pSample);
                drop(ManuallyDrop::into_inner(o.pEvents));
                match r {
                    Ok(()) => {
                        if let Some(s) = sample {
                            self.deliver(&s, out)?;
                        }
                        return Ok(true);
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(false),
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                        let t = self.t.GetOutputAvailableType(self.ids.1, 0)?;
                        self.t.SetOutputType(self.ids.1, &t, 0)?;
                        // With events, the picture is announced again.
                        if self.events.is_some() {
                            return Ok(false);
                        }
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }
    }
    fn deliver(&self, s: &IMFSample, out: &Output) -> Result<()> {
        unsafe {
            let key = s.GetUINT32(&MFSampleExtension_CleanPoint).is_ok_and(|v| v != 0);
            let time = s.GetSampleTime()? / 10;
            let b = s.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let data = std::slice::from_raw_parts(p, n as usize);
            // Most encoders repeat the parameter sets by themselves. The others keep them in the output type.
            let sets = if key && !has_sets(data) { self.sets() } else { vec![] };
            if sets.is_empty() {
                out(key, time, data)
            } else {
                out(key, time, &[&sets, data].concat())
            }
            Ok(b.Unlock()?)
        }
    }
    fn sets(&self) -> Vec<u8> {
        unsafe {
            let read = || -> Result<Vec<u8>> {
                let t = self.t.GetOutputCurrentType(self.ids.1)?;
                let mut v = vec![0; t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER)? as usize];
                t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut v, None)?;
                Ok(v)
            };
            read().unwrap_or_default()
        }
    }
}

/// Whether a picture brings its sequence parameters along. They come before the picture itself, so the search ends there.
fn has_sets(h264: &[u8]) -> bool {
    h264.windows(4).filter(|w| w[..3] == [0, 0, 1]).map(|w| w[3] & 31).find(|k| matches!(k, 1 | 5 | 7)) == Some(7)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_parameter_sets() {
        assert!(has_sets(&[0, 0, 0, 1, 9, 16, 0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 9]));
        assert!(!has_sets(&[0, 0, 0, 1, 9, 16, 0, 0, 1, 0x65, 9, 0, 0, 1, 0x67, 1]));
        assert!(!has_sets(&[]) && !has_sets(&[0, 0, 1]));
    }
}
