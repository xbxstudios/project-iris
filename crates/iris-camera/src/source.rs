use crate::{camera::attributes, link::*, picture::placeholder};
use std::{
    collections::VecDeque,
    ffi::c_void,
    ptr::*,
    sync::atomic::{AtomicBool, Ordering::SeqCst},
    sync::*,
    time::*,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::{KernelStreaming::*, MediaFoundation::*},
        System::Com::{StructuredStorage::PROPVARIANT, *},
    },
};
use windows_core::implement;

fn err<T>(h: HRESULT) -> Result<T> {
    Err(h.into())
}
fn down() -> Error {
    MF_E_SHUTDOWN.into()
}
const PIN_CAPTURE: GUID = GUID::from_u128(0xfb6c4281_0353_11d1_905f_0000c0cc16ba);

struct State {
    queue: Option<IMFMediaEventQueue>,
    alloc: Option<IMFVideoSampleAllocator>,
    state: MF_STREAM_STATE,
    tokens: VecDeque<Option<IUnknown>>,
    period: u64,
    epoch: u32,
    /// What `alloc` hands out, and whether it is set up for that.
    kind: IMFMediaType,
    ready: bool,
    /// For the app's log. Kept here until there is a link to it.
    notes: Vec<Note>,
    quit: bool,
    source: Option<IMFMediaSource>,
}
unsafe impl Send for State {}
impl State {
    fn note(&mut self, step: Step, value: u32) {
        self.notes.push(Note::now(step, value));
    }
    /// Pictures can be asked for from now on. Without a type it goes on with the one it had.
    fn run(&mut self, t: Option<IMFMediaType>) -> Result<()> {
        if let Some(t) = t {
            let r = unsafe { t.GetUINT64(&MF_MT_FRAME_RATE)? };
            self.period = 1000 * (r & 0xffff_ffff) / (r >> 32).max(1);
            (self.kind, self.ready) = (t, false);
        }
        if !self.ready {
            let a = self.alloc.as_ref().ok_or(Error::from(MF_E_NOT_INITIALIZED))?;
            unsafe { a.InitializeSampleAllocator(10, &self.kind)? };
            self.ready = true;
        }
        self.state = MF_STREAM_STATE_RUNNING;
        self.note(Step::Started, (1000 / self.period.max(1)) as u32);
        Ok(())
    }
    fn halt(&mut self) {
        self.tokens.clear();
        self.state = MF_STREAM_STATE_STOPPED;
        self.epoch += 1;
        self.note(Step::Stopped, 0);
    }
}
struct Core {
    st: Mutex<State>,
    cv: Condvar,
    empty: Vec<u8>,
}

#[implement(IMFMediaStream2, IKsControl)]
struct Stream {
    core: Arc<Core>,
    desc: IMFStreamDescriptor,
    attrs: IMFAttributes,
}

fn media_type(fps: u32) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, (W as u64) << 32 | H as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
        for (k, v) in [
            (&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32),
            (&MF_MT_ALL_SAMPLES_INDEPENDENT, 1),
            (&MF_MT_DEFAULT_STRIDE, W as u32),
            (&MF_MT_FIXED_SIZE_SAMPLES, 1),
            (&MF_MT_SAMPLE_SIZE, LEN as u32),
            (&MF_MT_AVG_BITRATE, LEN as u32 * 8 * fps),
            // Says how the colors are stored, so every app shows the same picture as the preview.
            (&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32),
            (&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32),
            (&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32),
            (&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32),
        ] {
            t.SetUINT32(k, v)?;
        }
        Ok(t)
    }
}
fn describe(a: &IMFAttributes) -> Result<()> {
    unsafe {
        a.SetGUID(&MF_DEVICESTREAM_STREAM_CATEGORY, &PIN_CAPTURE)?;
        a.SetUINT32(&MF_DEVICESTREAM_STREAM_ID, 0)?;
        a.SetUINT32(&MF_DEVICESTREAM_FRAMESERVER_SHARED, 1)?;
        a.SetUINT32(&MF_DEVICESTREAM_ATTRIBUTE_FRAMESOURCE_TYPES, MFFrameSourceTypes_Color.0 as u32)
    }
}

impl Stream {
    fn create() -> Result<ComObject<Stream>> {
        unsafe {
            let types = [Some(media_type(30)?), Some(media_type(60)?)];
            let desc = MFCreateStreamDescriptor(0, &types)?;
            desc.GetMediaTypeHandler()?.SetCurrentMediaType(types[0].as_ref())?;
            describe(&desc.cast()?)?;
            let attrs = attributes(8)?;
            describe(&attrs)?;
            let st = State {
                queue: Some(MFCreateEventQueue()?),
                alloc: None,
                state: MF_STREAM_STATE_STOPPED,
                tokens: Default::default(),
                period: 33,
                epoch: 0,
                kind: types[0].clone().unwrap(),
                ready: false,
                notes: vec![Note::now(Step::Opened, 0)],
                quit: false,
                source: None,
            };
            let core = Arc::new(Core { st: Mutex::new(st), cv: Condvar::new(), empty: placeholder() });
            let c = core.clone();
            std::thread::spawn(move || {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                work(&c);
                CoUninitialize();
            });
            Ok(ComObject::new(Stream { core, desc, attrs }))
        }
    }
    fn q(&self) -> Result<IMFMediaEventQueue> {
        self.core.st.lock().unwrap().queue.clone().ok_or_else(down)
    }
    fn start(&self, t: IMFMediaType) -> Result<()> {
        unsafe {
            let mut s = self.core.st.lock().unwrap();
            s.run(Some(t))?;
            self.core.cv.notify_all();
            s.queue.as_ref().ok_or_else(down)?.QueueEventParamVar(
                MEStreamStarted.0 as u32,
                &GUID::zeroed(),
                S_OK,
                null(),
            )
        }
    }
    fn stop(&self) -> Result<()> {
        unsafe {
            let mut s = self.core.st.lock().unwrap();
            s.halt();
            s.ready = false;
            if let Some(a) = &s.alloc {
                let _ = a.UninitializeSampleAllocator();
            }
            s.queue.as_ref().ok_or_else(down)?.QueueEventParamVar(
                MEStreamStopped.0 as u32,
                &GUID::zeroed(),
                S_OK,
                null(),
            )?;
            self.core.cv.notify_all();
            Ok(())
        }
    }
    fn shutdown(&self) {
        let (queue, _source, _alloc) = {
            let mut s = self.core.st.lock().unwrap();
            s.quit = true;
            s.note(Step::Closed, 0);
            s.tokens.clear();
            self.core.cv.notify_all();
            (s.queue.take(), s.source.take(), s.alloc.take())
        };
        // Outside the lock, because whoever waits for events is told now and may call back.
        if let Some(q) = queue {
            unsafe {
                let _ = q.Shutdown();
            }
        }
    }
}

/// Answers one request at a time, paced to the chosen frame rate.
fn work(c: &Core) {
    // Windows also loads this code into the app itself, which may not create the memory. There it stays without.
    let (mut link, mut last, mut seen) = (Link::create().ok(), Instant::now(), 0);
    // The start whose first pictures were noted: any picture, and one from the phone.
    let (mut any, mut real) = (None, None);
    loop {
        let (token, period, epoch) = {
            let mut s = c.st.lock().unwrap();
            loop {
                let running = s.state == MF_STREAM_STATE_RUNNING;
                if running && link.is_none() {
                    link = Link::create().ok();
                }
                if let Some(l) = &link {
                    s.notes.drain(..).for_each(|n| l.note(n));
                }
                if s.quit {
                    return;
                }
                if running {
                    // An open camera is in use, also before the first picture. The app must not recreate it now.
                    if let Some(l) = &link {
                        l.reading();
                    }
                    if let Some(t) = s.tokens.pop_front() {
                        break (t, s.period, s.epoch);
                    }
                }
                s = if running {
                    c.cv.wait_timeout(s, Duration::from_millis(250)).unwrap().0
                } else {
                    c.cv.wait(s).unwrap()
                };
            }
        };
        let ms = Duration::from_millis;
        std::thread::sleep(ms(period * 3 / 4).saturating_sub(last.elapsed()));
        if let Some(l) = &link {
            l.reading();
            // Prefers a fresh frame over an old one.
            while l.seq() == seen && last.elapsed() < if l.newest().is_some() { ms(period * 3 / 2) } else { ms(period) }
            {
                l.wait(5);
            }
            seen = l.seq();
        } else {
            std::thread::sleep(ms(period).saturating_sub(last.elapsed()));
        }
        last = Instant::now();
        let mut s = c.st.lock().unwrap();
        if s.quit {
            continue;
        }
        // The app left meanwhile. Reporting an error now would break the stream for the next one.
        if s.epoch != epoch || s.state != MF_STREAM_STATE_RUNNING {
            continue;
        }
        let phone = link.as_ref().and_then(|l| l.newest());
        match deliver(&s, phone.unwrap_or(c.empty.as_ptr()), token) {
            Ok(()) => {
                if any.replace(epoch) != Some(epoch) {
                    s.note(Step::First, 0);
                }
                if phone.is_some() && real.replace(epoch) != Some(epoch) {
                    s.note(Step::Phone, 0);
                }
            }
            Err(e) => {
                s.note(Step::Failed, e.code().0 as u32);
                if let Some(q) = &s.queue {
                    unsafe {
                        let _ = q.QueueEventParamVar(MEError.0 as u32, &GUID::zeroed(), e.code(), null());
                    }
                }
            }
        }
    }
}
fn deliver(s: &State, from: *const u8, token: Option<IUnknown>) -> Result<()> {
    unsafe {
        let alloc = s.alloc.as_ref().ok_or(Error::from(MF_E_NOT_INITIALIZED))?;
        let mut tries = 0;
        let sample = loop {
            match alloc.AllocateSample() {
                Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY && tries < 50 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(1));
                }
                r => break r?,
            }
        };
        let buf = sample.GetBufferByIndex(0)?;
        let b: IMF2DBuffer2 = buf.cast()?;
        let (mut p, mut pitch, mut start, mut len) = (null_mut(), 0, null_mut(), 0);
        b.Lock2DSize(MF2DBuffer_LockFlags_Write, &mut p, &mut pitch, &mut start, &mut len)?;
        for y in 0..H * 3 / 2 {
            copy_nonoverlapping(from.add(y * W), p.offset(y as isize * pitch as isize), W);
        }
        b.Unlock2D()?;
        let _ = buf.SetCurrentLength(LEN as u32);
        sample.SetSampleTime(MFGetSystemTime())?;
        sample.SetSampleDuration(s.period as i64 * 10_000)?;
        if let Some(t) = token {
            sample.SetUnknown(&MFSampleExtension_Token, &t)?;
        }
        s.queue.as_ref().ok_or_else(down)?.QueueEventParamUnk(MEMediaSample.0 as u32, &GUID::zeroed(), S_OK, &sample)
    }
}

macro_rules! events {
    ($t:ty) => {
        impl IMFMediaEventGenerator_Impl for $t {
            fn GetEvent(&self, f: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> {
                let q = self.q()?;
                unsafe { q.GetEvent(f.0) }
            }
            fn BeginGetEvent(&self, cb: Ref<'_, IMFAsyncCallback>, st: Ref<'_, IUnknown>) -> Result<()> {
                unsafe { self.q()?.BeginGetEvent(cb.as_ref(), st.as_ref()) }
            }
            fn EndGetEvent(&self, r: Ref<'_, IMFAsyncResult>) -> Result<IMFMediaEvent> {
                unsafe { self.q()?.EndGetEvent(r.as_ref()) }
            }
            fn QueueEvent(&self, m: u32, g: *const GUID, h: HRESULT, v: *const PROPVARIANT) -> Result<()> {
                unsafe { self.q()?.QueueEventParamVar(m, g, h, v) }
            }
        }
    };
}
macro_rules! no_controls {
    ($t:ty) => {
        impl IKsControl_Impl for $t {
            fn KsProperty(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> {
                err(ERROR_SET_NOT_FOUND.to_hresult())
            }
            fn KsMethod(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> {
                err(ERROR_SET_NOT_FOUND.to_hresult())
            }
            fn KsEvent(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> {
                err(ERROR_SET_NOT_FOUND.to_hresult())
            }
        }
    };
}
events!(Stream_Impl);
events!(Source_Impl);
no_controls!(Stream_Impl);
no_controls!(Source_Impl);

impl IMFMediaStream_Impl for Stream_Impl {
    fn GetMediaSource(&self) -> Result<IMFMediaSource> {
        self.core.st.lock().unwrap().source.clone().ok_or_else(down)
    }
    fn GetStreamDescriptor(&self) -> Result<IMFStreamDescriptor> {
        Ok(self.desc.clone())
    }
    fn RequestSample(&self, t: Ref<'_, IUnknown>) -> Result<()> {
        let mut s = self.core.st.lock().unwrap();
        if s.queue.is_none() {
            return Err(down());
        }
        // Kept for later, it would leave the other side waiting for a picture that does not come.
        if s.state != MF_STREAM_STATE_RUNNING {
            return err(MF_E_INVALIDREQUEST);
        }
        s.tokens.push_back(t.as_ref().cloned());
        self.core.cv.notify_all();
        Ok(())
    }
}
impl IMFMediaStream2_Impl for Stream_Impl {
    /// Like Microsoft's sample: no events, and the memory for pictures stays, so the stream can go on at once.
    fn SetStreamState(&self, v: MF_STREAM_STATE) -> Result<()> {
        let mut s = self.core.st.lock().unwrap();
        match v {
            _ if v == s.state => return Ok(()),
            MF_STREAM_STATE_RUNNING => s.run(None)?,
            MF_STREAM_STATE_STOPPED => s.halt(),
            MF_STREAM_STATE_PAUSED if s.state == MF_STREAM_STATE_RUNNING => {
                s.state = v;
                s.note(Step::Paused, 0);
            }
            _ => return err(MF_E_INVALID_STATE_TRANSITION),
        }
        self.core.cv.notify_all();
        Ok(())
    }
    fn GetStreamState(&self) -> Result<MF_STREAM_STATE> {
        Ok(self.core.st.lock().unwrap().state)
    }
}

#[implement(IMFMediaSourceEx, IMFGetService, IKsControl, IMFSampleAllocatorControl)]
struct Source {
    queue: Mutex<Option<IMFMediaEventQueue>>,
    pd: IMFPresentationDescriptor,
    attrs: IMFAttributes,
    stream: ComObject<Stream>,
    selected: AtomicBool,
}

pub fn create(from: &IMFAttributes) -> Result<IMFMediaSourceEx> {
    unsafe {
        let attrs = attributes(8)?;
        from.CopyAllItems(&attrs)?;
        let all = MFCreateSensorProfileCollection()?;
        for (id, f) in [
            (KSCAMERAPROFILE_Legacy, w!("((RES==;FRT<=30,1;SUT==))")),
            (KSCAMERAPROFILE_HighFrameRate, w!("((RES==;FRT>=60,1;SUT==))")),
        ] {
            let p = MFCreateSensorProfile(&id, 0, None)?;
            p.AddProfileFilter(0, f)?;
            all.AddProfile(&p)?;
        }
        attrs.SetUnknown(&MF_DEVICEMFT_SENSORPROFILE_COLLECTION, &all)?;
        let stream = Stream::create()?;
        let pd = MFCreatePresentationDescriptor(Some(&[Some(stream.desc.clone())]))?;
        let o = ComObject::new(Source {
            queue: Mutex::new(Some(MFCreateEventQueue()?)),
            pd,
            attrs,
            stream: stream.clone(),
            selected: AtomicBool::new(false),
        });
        let ex: IMFMediaSourceEx = o.to_interface();
        stream.core.st.lock().unwrap().source = Some(ex.cast()?);
        Ok(ex)
    }
}
impl Source {
    fn q(&self) -> Result<IMFMediaEventQueue> {
        self.queue.lock().unwrap().clone().ok_or_else(down)
    }
}
impl IMFMediaSource_Impl for Source_Impl {
    fn GetCharacteristics(&self) -> Result<u32> {
        Ok(MFMEDIASOURCE_IS_LIVE.0 as u32)
    }
    fn CreatePresentationDescriptor(&self) -> Result<IMFPresentationDescriptor> {
        self.q()?;
        unsafe { self.pd.Clone() }
    }
    fn Start(&self, pd: Ref<'_, IMFPresentationDescriptor>, fmt: *const GUID, _: *const PROPVARIANT) -> Result<()> {
        unsafe {
            let q = self.q()?;
            if !fmt.is_null() && *fmt != GUID::zeroed() {
                return err(MF_E_UNSUPPORTED_TIME_FORMAT);
            }
            let (mut on, mut d) = (BOOL(0), None);
            pd.ok()?.GetStreamDescriptorByIndex(0, &mut on, &mut d)?;
            let was = self.selected.swap(on.as_bool(), SeqCst);
            if on.as_bool() {
                let u: IMFMediaStream2 = self.stream.to_interface();
                q.QueueEventParamUnk(
                    if was { MEUpdatedStream } else { MENewStream }.0 as u32,
                    &GUID::zeroed(),
                    S_OK,
                    &u,
                )?;
                self.stream.start(d.unwrap().GetMediaTypeHandler()?.GetCurrentMediaType()?)?;
            } else if was {
                self.stream.stop()?;
            }
            q.QueueEventParamVar(MESourceStarted.0 as u32, &GUID::zeroed(), S_OK, &PROPVARIANT::from(MFGetSystemTime()))
        }
    }
    fn Stop(&self) -> Result<()> {
        let q = self.q()?;
        if self.selected.swap(false, SeqCst) {
            self.stream.stop()?;
        }
        unsafe { q.QueueEventParamVar(MESourceStopped.0 as u32, &GUID::zeroed(), S_OK, null()) }
    }
    fn Pause(&self) -> Result<()> {
        err(MF_E_INVALID_STATE_TRANSITION)
    }
    fn Shutdown(&self) -> Result<()> {
        let q = self.queue.lock().unwrap().take().ok_or_else(down)?;
        self.stream.shutdown();
        unsafe {
            let _ = q.Shutdown();
        }
        Ok(())
    }
}
impl IMFMediaSourceEx_Impl for Source_Impl {
    fn GetSourceAttributes(&self) -> Result<IMFAttributes> {
        Ok(self.attrs.clone())
    }
    fn GetStreamAttributes(&self, id: u32) -> Result<IMFAttributes> {
        if id == 0 {
            Ok(self.stream.attrs.clone())
        } else {
            err(MF_E_INVALIDSTREAMNUMBER)
        }
    }
    fn SetD3DManager(&self, m: Ref<'_, IUnknown>) -> Result<()> {
        if let (Some(m), Some(a)) = (m.as_ref(), &self.stream.core.st.lock().unwrap().alloc) {
            unsafe {
                a.SetDirectXManager(m)?;
            }
        }
        Ok(())
    }
}
impl IMFGetService_Impl for Source_Impl {
    fn GetService(&self, _: *const GUID, _: *const GUID, o: *mut *mut c_void) -> Result<()> {
        if !o.is_null() {
            unsafe { *o = null_mut() }
        }
        err(MF_E_UNSUPPORTED_SERVICE)
    }
}
impl IMFSampleAllocatorControl_Impl for Source_Impl {
    fn SetDefaultAllocator(&self, id: u32, a: Ref<'_, IUnknown>) -> Result<()> {
        if id != 0 {
            return err(MF_E_INVALIDSTREAMNUMBER);
        }
        self.stream.core.st.lock().unwrap().alloc = Some(a.ok()?.cast()?);
        Ok(())
    }
    fn GetAllocatorUsage(&self, id: u32, i: *mut u32, u: *mut MFSampleAllocatorUsage) -> Result<()> {
        unsafe {
            *i = id;
            *u = MFSampleAllocatorUsage_UsesProvidedAllocator;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the camera service, which would hand over the allocator and ask for pictures.
    fn stream() -> ComObject<Stream> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, 0).unwrap();
            let s = Stream::create().unwrap();
            let mut a = null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocator::IID, &mut a).unwrap();
            s.core.st.lock().unwrap().alloc = Some(IMFVideoSampleAllocator::from_raw(a));
            s
        }
    }
    fn next(s: &IMFMediaStream2) -> u32 {
        unsafe { s.GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0)).unwrap().GetType().unwrap() }
    }
    #[test]
    fn a_stream_goes_on_after_it_was_stopped_or_paused() {
        let _alone = ALONE.lock();
        LOCAL.store(true, SeqCst);
        let o = stream();
        let s: IMFMediaStream2 = o.to_interface();
        let picture = MEMediaSample.0 as u32;
        unsafe {
            assert!(s.RequestSample(None).is_err(), "not started yet");
            o.start(media_type(30).unwrap()).unwrap();
            assert_eq!(next(&s), MEStreamStarted.0 as u32);
            s.RequestSample(None).unwrap();
            assert_eq!(next(&s), picture);
            for v in [MF_STREAM_STATE_STOPPED, MF_STREAM_STATE_PAUSED] {
                s.SetStreamState(v).unwrap();
                assert!(s.RequestSample(None).is_err());
                s.SetStreamState(MF_STREAM_STATE_RUNNING).unwrap();
                s.RequestSample(None).unwrap();
                assert_eq!(next(&s), picture, "no other event and no error");
            }
            // A full stop gives the memory back, and going on takes it again.
            o.stop().unwrap();
            assert_eq!(next(&s), MEStreamStopped.0 as u32);
            s.SetStreamState(MF_STREAM_STATE_RUNNING).unwrap();
            s.RequestSample(None).unwrap();
            assert_eq!(next(&s), picture);
        }
        o.shutdown();
        // The next test expects the memory to be gone.
        while Link::attach().is_ok() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
