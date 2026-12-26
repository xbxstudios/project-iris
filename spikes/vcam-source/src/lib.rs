//! Throwaway spike: Media Foundation virtual camera source loaded by the Windows Camera Frame Server.
#![allow(non_snake_case, clippy::missing_safety_doc)]
#[path = "../../shared.rs"]
mod shared;
use shared::*;
use std::{ffi::c_void, io::Write, ptr::*, sync::{atomic::*, *}, time::*};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}}, Media::{KernelStreaming::*, MediaFoundation::*},
    Security::{Authorization::*, *}, System::{Com::{StructuredStorage::*, *}, LibraryLoader::*, Memory::*, Registry::*, RemoteDesktop::*, SystemInformation::*, Threading::*}}};

static OBJECTS: AtomicI32 = AtomicI32::new(0);
struct Alive;
impl Alive { fn new() -> Self { OBJECTS.fetch_add(1, Ordering::SeqCst); Alive } }
impl Drop for Alive { fn drop(&mut self) { OBJECTS.fetch_sub(1, Ordering::SeqCst); } }

fn log(s: impl AsRef<str>) {
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("C:\\ProgramData\\IrisSpike\\source.log") {
        let _ = writeln!(f, "{} pid={} {}", now_ms(), std::process::id(), s.as_ref());
    }
}
fn who(at: &str) { unsafe {
    let mut t = HANDLE::default();
    let imp = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut t).is_ok();
    if imp { let _ = CloseHandle(t); }
    log(format!("{at}: impersonating={imp} process user={:?}", std::env::var("USERNAME").ok()));
} }
fn err<T>(h: HRESULT) -> Result<T> { Err(h.into()) }
const PINNAME_CAPTURE: GUID = GUID::from_u128(0xfb6c4281_0353_11d1_905f_0000c0cc16ba);

// ---------- shared memory, created here because only a service may create Global\ sections ----------
struct Link { map: HANDLE, ptr: *mut u8, evt: HANDLE }
unsafe impl Send for Link {}
unsafe impl Sync for Link {}
impl Link {
    /// Called from the worker once streaming starts: the source is also activated inside the unelevated app, where this would fail.
    fn open() -> Result<Self> { unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:(A;;GA;;;SY)(A;;GA;;;LS)(A;;GRGW;;;IU)"), SDDL_REVISION_1, &mut sd, None)?;
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
        let r = (|| {
            let map = CreateFileMappingW(INVALID_HANDLE_VALUE, Some(&sa), PAGE_READWRITE, 0, CTL_BYTES as u32, &HSTRING::from(CTL_NAME))?;
            let evt = CreateEventW(Some(&sa), false, false, &HSTRING::from(EVT_NAME))?;
            let v = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, CTL_BYTES);
            if v.Value.is_null() { return Err(Error::from_win32()); }
            Ok(Link { map, ptr: v.Value as _, evt })
        })();
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        let l = r?;
        let mut s = 0; let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut s);
        l.ctl().src_pid.store(GetCurrentProcessId(), Ordering::Relaxed);
        l.ctl().src_session.store(s, Ordering::Relaxed);
        Ok(l)
    } }
    fn ctl(&self) -> &Ctl { unsafe { &*(self.ptr as *const Ctl) } }
}
impl Drop for Link { fn drop(&mut self) { unsafe {
    let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.ptr as _ });
    let _ = CloseHandle(self.map); let _ = CloseHandle(self.evt);
} } }

fn placeholder() -> Vec<u8> {
    let (w, h) = (W as usize, H as usize);
    let mut d = vec![28u8; NV12_LEN];
    d[w * h..].fill(128);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    for y in 0..h { for x in 0..w {
        let r = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
        if (84.0..92.0).contains(&r) || r < 30.0 { d[y * w + x] = 110; }
    } }
    d
}

struct Gpu { dev: ID3D11Device, ctx: ID3D11DeviceContext, hold: ID3D11Texture2D, stage: ID3D11Texture2D, tex: Vec<(ID3D11Texture2D, IDXGIKeyedMutex)>, generation: u32 }
unsafe impl Send for Gpu {}
impl Gpu {
    fn new(m: &IUnknown) -> Result<Self> { unsafe {
        let m: IMFDXGIDeviceManager = m.cast()?;
        let h = m.OpenDeviceHandle()?;
        let mut p = null_mut();
        let r = m.GetVideoService(h, &ID3D11Device::IID, &mut p);
        let _ = m.CloseDeviceHandle(h);
        r?;
        Self::with(ID3D11Device::from_raw(p))
    } }
    /// Clients that ask for CPU frames give us no device, so the service opens the shared textures with its own.
    fn own() -> Result<Self> { unsafe {
        let mut d = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        Self::with(d.unwrap())
    } }
    fn with(dev: ID3D11Device) -> Result<Self> { unsafe {
        let ctx = dev.GetImmediateContext()?;
        let _ = ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let ph = placeholder();
        let desc = D3D11_TEXTURE2D_DESC { Width: W, Height: H, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() };
        let init = D3D11_SUBRESOURCE_DATA { pSysMem: ph.as_ptr() as _, SysMemPitch: W, SysMemSlicePitch: 0 };
        let mut hold = None;
        dev.CreateTexture2D(&desc, Some(&init), Some(&mut hold))?;
        let mut stage = None;
        dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc }, None, Some(&mut stage))?;
        Ok(Gpu { dev, ctx, hold: hold.unwrap(), stage: stage.unwrap(), tex: vec![], generation: 0 })
    } }
    fn sync(&mut self, g: u32) -> Result<()> { unsafe {
        if self.generation == g { return Ok(()); }
        self.tex.clear();
        let d1: ID3D11Device1 = self.dev.cast()?;
        for i in 0..SLOTS {
            let t: ID3D11Texture2D = d1.OpenSharedResourceByName(&HSTRING::from(format!("{TEX_NAME}{i}")), DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0)?;
            let k = t.cast()?;
            self.tex.push((t, k));
        }
        self.generation = g;
        log("opened shared GPU textures by name");
        Ok(())
    } }
}

// ---------- stream ----------
struct St { queue: Option<IMFMediaEventQueue>, alloc: Option<IMFVideoSampleAllocator>, gpu: Option<Gpu>, own: Option<Gpu>, state: MF_STREAM_STATE, tokens: std::collections::VecDeque<Option<IUnknown>>, period: u64, epoch: u32, quit: bool, source: Option<IMFMediaSource> }
unsafe impl Send for St {}
struct Core { st: Mutex<St>, cv: Condvar, link: OnceLock<Link>, ph: Vec<u8> }
#[implement(IMFMediaStream2, IKsControl)]
struct Stream { core: Arc<Core>, desc: IMFStreamDescriptor, attrs: IMFAttributes, _a: Alive }

fn media_type(fps: u32) -> Result<IMFMediaType> { unsafe {
    let t = MFCreateMediaType()?;
    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
    t.SetUINT64(&MF_MT_FRAME_SIZE, (W as u64) << 32 | H as u64)?; t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
    t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?; t.SetUINT32(&MF_MT_DEFAULT_STRIDE, W)?; t.SetUINT32(&MF_MT_FIXED_SIZE_SAMPLES, 1)?;
    t.SetUINT32(&MF_MT_SAMPLE_SIZE, NV12_LEN as u32)?; t.SetUINT32(&MF_MT_AVG_BITRATE, NV12_LEN as u32 * 8 * fps)?;
    Ok(t)
} }
fn stream_attrs(a: &IMFAttributes) -> Result<()> { unsafe {
    a.SetGUID(&MF_DEVICESTREAM_STREAM_CATEGORY, &PINNAME_CAPTURE)?; a.SetUINT32(&MF_DEVICESTREAM_STREAM_ID, 0)?;
    a.SetUINT32(&MF_DEVICESTREAM_FRAMESERVER_SHARED, 1)?; a.SetUINT32(&MF_DEVICESTREAM_ATTRIBUTE_FRAMESOURCE_TYPES, MFFrameSourceTypes_Color.0 as u32)
} }
impl Stream {
    fn create() -> Result<ComObject<Stream>> { unsafe {
        let types = [Some(media_type(30)?), Some(media_type(60)?)];
        let desc = MFCreateStreamDescriptor(0, &types)?;
        desc.GetMediaTypeHandler()?.SetCurrentMediaType(types[0].as_ref())?;
        stream_attrs(&desc.cast()?)?;
        let mut a = None; MFCreateAttributes(&mut a, 8)?; let attrs = a.unwrap(); stream_attrs(&attrs)?;
        let core = Arc::new(Core { st: Mutex::new(St { queue: Some(MFCreateEventQueue()?), alloc: None, gpu: None, own: None, state: MF_STREAM_STATE_STOPPED, tokens: Default::default(), period: 33, epoch: 0, quit: false, source: None }), cv: Condvar::new(), link: OnceLock::new(), ph: placeholder() });
        let c = core.clone(); let alive = Alive::new();
        std::thread::spawn(move || { let _k = alive; let _ = CoInitializeEx(None, COINIT_MULTITHREADED); worker(&c); });
        Ok(ComObject::new(Stream { core, desc, attrs, _a: Alive::new() }))
    } }
    fn q(&self) -> Result<IMFMediaEventQueue> { self.core.st.lock().unwrap().queue.clone().ok_or(MF_E_SHUTDOWN.into()) }
    fn start(&self, t: Option<&IMFMediaType>) -> Result<()> { unsafe {
        let mut s = self.core.st.lock().unwrap();
        if let Some(t) = t {
            let r = t.GetUINT64(&MF_MT_FRAME_RATE)?; s.period = 1000 * (r & 0xffff_ffff) / (r >> 32).max(1);
            s.alloc.as_ref().ok_or(Error::from(MF_E_NOT_INITIALIZED))?.InitializeSampleAllocator(10, t)?;
        }
        s.state = MF_STREAM_STATE_RUNNING;
        log(format!("stream start period={}ms gpu={}", s.period, s.gpu.is_some()));
        s.queue.as_ref().ok_or(Error::from(MF_E_SHUTDOWN))?.QueueEventParamVar(MEStreamStarted.0 as u32, &GUID::zeroed(), S_OK, null())
    } }
    fn stop(&self) -> Result<()> { unsafe {
        let mut s = self.core.st.lock().unwrap();
        s.tokens.clear(); s.state = MF_STREAM_STATE_STOPPED; s.epoch += 1;
        if let Some(a) = &s.alloc { let _ = a.UninitializeSampleAllocator(); }
        log("stream stop");
        s.queue.as_ref().ok_or(Error::from(MF_E_SHUTDOWN))?.QueueEventParamVar(MEStreamStopped.0 as u32, &GUID::zeroed(), S_OK, null())
    } }
    fn shutdown(&self) { unsafe {
        let mut s = self.core.st.lock().unwrap();
        s.quit = true; s.tokens.clear(); s.source = None; s.gpu = None; s.own = None; s.alloc = None;
        if let Some(q) = s.queue.take() { let _ = q.Shutdown(); }
        self.core.cv.notify_all(); log("stream shutdown");
    } }
}
fn worker(c: &Core) {
    let mut last = Instant::now(); let mut last_seq = 0;
    loop {
        let (token, period, epoch) = {
            let mut s = c.st.lock().unwrap();
            loop {
                if s.quit { return; }
                if s.state == MF_STREAM_STATE_RUNNING { if let Some(t) = s.tokens.pop_front() { break (t, s.period, s.epoch); } }
                s = c.cv.wait(s).unwrap();
            }
        };
        if c.link.get().is_none() { who("worker"); let r = Link::open(); log(format!("shared memory ok={} {:?}", r.is_ok(), r.as_ref().err())); if let Ok(l) = r { let _ = c.link.set(l); } }
        let Some(link) = c.link.get() else { std::thread::sleep(Duration::from_millis(period)); let mut s = c.st.lock().unwrap(); if s.quit { return; } let _ = deliver(c, None, &mut s, token); continue };
        let ctl = link.ctl();
        // Pace to the negotiated rate, then prefer a fresh frame over an old one.
        let min = Duration::from_millis(period * 3 / 4);
        if last.elapsed() < min { std::thread::sleep(min - last.elapsed()); }
        while ctl.seq.load(Ordering::Acquire) == last_seq && last.elapsed() < Duration::from_micros(if live(ctl) { period * 1500 } else { period * 1000 }) {
            unsafe { WaitForSingleObject(link.evt, 5) };
        }
        last_seq = ctl.seq.load(Ordering::Acquire);
        last = Instant::now();
        let mut s = c.st.lock().unwrap();
        if s.quit { return; }
        // The client left while we waited. Reporting an error here would poison the stream for the next client.
        if s.epoch != epoch || s.state != MF_STREAM_STATE_RUNNING { continue; }
        match deliver(c, Some(link), &mut s, token) { Ok(()) => { ctl.delivered.fetch_add(1, Ordering::Relaxed); }
            Err(e) => { ctl.last_hr.store(e.code().0, Ordering::Relaxed); log(format!("deliver: {e:?}"));
                if let Some(q) = &s.queue { unsafe { let _ = q.QueueEventParamVar(MEError.0 as u32, &GUID::zeroed(), e.code(), null()); } } } }
    }
}
fn live(c: &Ctl) -> bool { unsafe { GetTickCount64() }.saturating_sub(c.producer_beat.load(Ordering::Acquire)) < 500 }
unsafe fn acquire(k: &IDXGIKeyedMutex, ms: u32) -> bool { (k.vtable().AcquireSync)(k.as_raw(), 0, ms) == S_OK }
fn deliver(c: &Core, link: Option<&Link>, s: &mut St, token: Option<IUnknown>) -> Result<()> { unsafe {
    let none = std::mem::zeroed::<Ctl>();
    let ctl = link.map_or(&none, |l| l.ctl());
    let live = live(ctl);
    let (mode, slot) = (ctl.mode.load(Ordering::Acquire), ctl.latest.load(Ordering::Acquire) as usize % SLOTS);
    let alloc = s.alloc.clone().ok_or(Error::from(MF_E_NOT_INITIALIZED))?;
    let mut n = 0;
    let sample = loop { match alloc.AllocateSample() { Ok(x) => break x, Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY && n < 50 => { n += 1; std::thread::sleep(Duration::from_millis(1)); } Err(e) => return Err(e) } };
    let buf = sample.GetBufferByIndex(0)?;
    if !live { ctl.placeholders.fetch_add(1, Ordering::Relaxed); }
    let dx = buf.cast::<IMFDXGIBuffer>().ok();
    if let (Some(dx), Some(g)) = (&dx, s.gpu.as_mut()) {
        let mut p = null_mut(); dx.GetResource(&ID3D11Texture2D::IID, &mut p)?;
        let dst = ID3D11Texture2D::from_raw(p); let sub = dx.GetSubresourceIndex()?;
        if live && mode == 2 {
            if let Err(e) = g.sync(ctl.generation.load(Ordering::Acquire)) { ctl.last_hr.store(e.code().0, Ordering::Relaxed); log(format!("open shared texture: {e:?}")); return Err(e); }
            let (t, k) = &g.tex[slot];
            if acquire(k, 8) { g.ctx.CopySubresourceRegion(&dst, sub, 0, 0, 0, t, 0, None); let _ = k.ReleaseSync(0); ctl.gpu_copies.fetch_add(1, Ordering::Relaxed); }
            else { g.ctx.CopySubresourceRegion(&dst, sub, 0, 0, 0, &g.hold, 0, None); }
        } else if live && mode == 1 {
            g.ctx.UpdateSubresource(&dst, sub, None, link.unwrap().ptr.add(slot_offset(slot)) as _, W, 0); ctl.cpu_copies.fetch_add(1, Ordering::Relaxed);
        } else { g.ctx.CopySubresourceRegion(&dst, sub, 0, 0, 0, &g.hold, 0, None); }
    } else {
        let b: IMF2DBuffer2 = buf.cast()?;
        let (mut p, mut pitch, mut st, mut len) = (null_mut(), 0, null_mut(), 0);
        b.Lock2DSize(MF2DBuffer_LockFlags_Write, &mut p, &mut pitch, &mut st, &mut len)?;
        let mut mapped = None;
        if live && mode == 2 {
            if s.own.is_none() { let g = Gpu::own(); log(format!("own device ok={} {:?}", g.is_ok(), g.as_ref().err())); s.own = Some(g?); }
            let g = s.own.as_mut().unwrap();
            if let Err(e) = g.sync(ctl.generation.load(Ordering::Acquire)) { log(format!("open shared texture: {e:?}")); ctl.last_hr.store(e.code().0, Ordering::Relaxed); }
            else { let (t, k) = &g.tex[slot]; if acquire(k, 8) { g.ctx.CopyResource(&g.stage, t); let _ = k.ReleaseSync(0); ctl.gpu_copies.fetch_add(1, Ordering::Relaxed); }
                let mut m = D3D11_MAPPED_SUBRESOURCE::default(); g.ctx.Map(&g.stage, 0, D3D11_MAP_READ, 0, Some(&mut m))?; mapped = Some(m); }
        }
        if let Some(m) = mapped { for y in 0..(H * 3 / 2) as usize { copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), p.offset(y as isize * pitch as isize), W as usize); }
            let g = s.own.as_ref().unwrap(); g.ctx.Unmap(&g.stage, 0); }
        else {
        let src = if live && mode == 1 { link.unwrap().ptr.add(slot_offset(slot)) as *const u8 } else { c.ph.as_ptr() };
        for y in 0..(H * 3 / 2) as usize { copy_nonoverlapping(src.add(y * W as usize), p.offset(y as isize * pitch as isize), W as usize); } }
        let _ = b.Unlock2D(); ctl.cpu_copies.fetch_add(1, Ordering::Relaxed);
    }
    let _ = buf.SetCurrentLength(NV12_LEN as u32);
    sample.SetSampleTime(MFGetSystemTime())?; sample.SetSampleDuration(s.period as i64 * 10_000)?;
    if let Some(t) = token { sample.SetUnknown(&MFSampleExtension_Token, &t)?; }
    s.queue.as_ref().ok_or(Error::from(MF_E_SHUTDOWN))?.QueueEventParamUnk(MEMediaSample.0 as u32, &GUID::zeroed(), S_OK, &sample)
} }

macro_rules! events { ($t:ty) => { impl IMFMediaEventGenerator_Impl for $t {
    fn GetEvent(&self, f: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> { let q = self.q()?; unsafe { q.GetEvent(f.0) } }
    fn BeginGetEvent(&self, cb: Ref<'_, IMFAsyncCallback>, st: Ref<'_, IUnknown>) -> Result<()> { unsafe { self.q()?.BeginGetEvent(cb.as_ref(), st.as_ref()) } }
    fn EndGetEvent(&self, r: Ref<'_, IMFAsyncResult>) -> Result<IMFMediaEvent> { unsafe { self.q()?.EndGetEvent(r.as_ref()) } }
    fn QueueEvent(&self, m: u32, g: *const GUID, h: HRESULT, v: *const PROPVARIANT) -> Result<()> { unsafe { self.q()?.QueueEventParamVar(m, g, h, v) } }
} } }
macro_rules! ks { ($t:ty) => { impl IKsControl_Impl for $t {
    fn KsProperty(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { err(ERROR_SET_NOT_FOUND.to_hresult()) }
    fn KsMethod(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { err(ERROR_SET_NOT_FOUND.to_hresult()) }
    fn KsEvent(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { err(ERROR_SET_NOT_FOUND.to_hresult()) }
} } }
events!(Stream_Impl); ks!(Stream_Impl); events!(Source_Impl); ks!(Source_Impl);
impl IMFMediaStream_Impl for Stream_Impl {
    fn GetMediaSource(&self) -> Result<IMFMediaSource> { self.core.st.lock().unwrap().source.clone().ok_or(MF_E_SHUTDOWN.into()) }
    fn GetStreamDescriptor(&self) -> Result<IMFStreamDescriptor> { Ok(self.desc.clone()) }
    fn RequestSample(&self, t: Ref<'_, IUnknown>) -> Result<()> {
        let mut s = self.core.st.lock().unwrap();
        if s.queue.is_none() { return err(MF_E_SHUTDOWN); }
        s.tokens.push_back(t.as_ref().cloned()); self.core.cv.notify_all(); Ok(())
    }
}
impl IMFMediaStream2_Impl for Stream_Impl {
    fn SetStreamState(&self, v: MF_STREAM_STATE) -> Result<()> {
        let cur = self.core.st.lock().unwrap().state;
        if cur == v { return Ok(()); }
        match v { MF_STREAM_STATE_RUNNING => { self.start(None)?; self.core.cv.notify_all(); Ok(()) } MF_STREAM_STATE_STOPPED => self.stop(),
            MF_STREAM_STATE_PAUSED if cur == MF_STREAM_STATE_RUNNING => { self.core.st.lock().unwrap().state = v; Ok(()) } _ => err(MF_E_INVALID_STATE_TRANSITION) }
    }
    fn GetStreamState(&self) -> Result<MF_STREAM_STATE> { Ok(self.core.st.lock().unwrap().state) }
}

// ---------- source ----------
#[implement(IMFMediaSourceEx, IMFGetService, IKsControl, IMFSampleAllocatorControl)]
struct Source { queue: Mutex<Option<IMFMediaEventQueue>>, pd: IMFPresentationDescriptor, attrs: IMFAttributes, stream: ComObject<Stream>, selected: AtomicBool, _a: Alive }
impl Source {
    fn create(from: &IMFAttributes) -> Result<IMFMediaSourceEx> { unsafe {
        let mut a = None; MFCreateAttributes(&mut a, 8)?; let attrs = a.unwrap(); from.CopyAllItems(&attrs)?;
        let col = MFCreateSensorProfileCollection()?;
        for (id, f) in [(KSCAMERAPROFILE_Legacy, w!("((RES==;FRT<=30,1;SUT==))")), (KSCAMERAPROFILE_HighFrameRate, w!("((RES==;FRT>=60,1;SUT==))"))] {
            let p = MFCreateSensorProfile(&id, 0, None)?; p.AddProfileFilter(0, f)?; col.AddProfile(&p)?;
        }
        attrs.SetUnknown(&MF_DEVICEMFT_SENSORPROFILE_COLLECTION, &col)?;
        let stream = Stream::create()?;
        let pd = MFCreatePresentationDescriptor(Some(&[Some(stream.desc.clone())]))?;
        let o = ComObject::new(Source { queue: Mutex::new(Some(MFCreateEventQueue()?)), pd, attrs, stream: stream.clone(), selected: AtomicBool::new(false), _a: Alive::new() });
        let ex: IMFMediaSourceEx = o.to_interface();
        stream.core.st.lock().unwrap().source = Some(ex.cast()?);
        Ok(ex)
    } }
    fn q(&self) -> Result<IMFMediaEventQueue> { self.queue.lock().unwrap().clone().ok_or(MF_E_SHUTDOWN.into()) }
}
impl IMFMediaSource_Impl for Source_Impl {
    fn GetCharacteristics(&self) -> Result<u32> { Ok(MFMEDIASOURCE_IS_LIVE.0 as u32) }
    fn CreatePresentationDescriptor(&self) -> Result<IMFPresentationDescriptor> { self.q()?; unsafe { self.pd.Clone() } }
    fn Start(&self, pd: Ref<'_, IMFPresentationDescriptor>, fmt: *const GUID, _pos: *const PROPVARIANT) -> Result<()> { unsafe {
        let q = self.q()?;
        if !fmt.is_null() && *fmt != GUID::zeroed() { return err(MF_E_UNSUPPORTED_TIME_FORMAT); }
        let (mut sel, mut d) = (BOOL(0), None);
        pd.ok()?.GetStreamDescriptorByIndex(0, &mut sel, &mut d)?;
        let was = self.selected.swap(sel.as_bool(), Ordering::SeqCst);
        if sel.as_bool() {
            let u: IMFMediaStream2 = self.stream.to_interface();
            q.QueueEventParamUnk(if was { MEUpdatedStream } else { MENewStream }.0 as u32, &GUID::zeroed(), S_OK, &u)?;
            self.stream.start(Some(&d.unwrap().GetMediaTypeHandler()?.GetCurrentMediaType()?))?;
        } else if was { self.stream.stop()?; }
        q.QueueEventParamVar(MESourceStarted.0 as u32, &GUID::zeroed(), S_OK, &PROPVARIANT::from(MFGetSystemTime()))
    } }
    fn Stop(&self) -> Result<()> { unsafe {
        let q = self.q()?;
        if self.selected.swap(false, Ordering::SeqCst) { self.stream.stop()?; }
        q.QueueEventParamVar(MESourceStopped.0 as u32, &GUID::zeroed(), S_OK, null())
    } }
    fn Pause(&self) -> Result<()> { err(MF_E_INVALID_STATE_TRANSITION) }
    fn Shutdown(&self) -> Result<()> { unsafe {
        let Some(q) = self.queue.lock().unwrap().take() else { return err(MF_E_SHUTDOWN) };
        self.stream.shutdown(); let _ = q.Shutdown(); Ok(())
    } }
}
impl IMFMediaSourceEx_Impl for Source_Impl {
    fn GetSourceAttributes(&self) -> Result<IMFAttributes> { Ok(self.attrs.clone()) }
    fn GetStreamAttributes(&self, id: u32) -> Result<IMFAttributes> { if id == 0 { Ok(self.stream.attrs.clone()) } else { err(MF_E_INVALIDSTREAMNUMBER) } }
    fn SetD3DManager(&self, m: Ref<'_, IUnknown>) -> Result<()> {
        let mut s = self.stream.core.st.lock().unwrap();
        match m.as_ref() {
            None => s.gpu = None,
            Some(m) => { let r = Gpu::new(m); log(format!("SetD3DManager gpu ok={} {:?}", r.is_ok(), r.as_ref().err())); s.gpu = Some(r?);
                if let Some(a) = &s.alloc { unsafe { a.SetDirectXManager(m)?; } } }
        }
        Ok(())
    }
}
impl IMFGetService_Impl for Source_Impl { fn GetService(&self, _: *const GUID, _: *const GUID, o: *mut *mut c_void) -> Result<()> { if !o.is_null() { unsafe { *o = null_mut() } } err(MF_E_UNSUPPORTED_SERVICE) } }
impl IMFSampleAllocatorControl_Impl for Source_Impl {
    fn SetDefaultAllocator(&self, id: u32, a: Ref<'_, IUnknown>) -> Result<()> { if id != 0 { return err(MF_E_INVALIDSTREAMNUMBER); } self.stream.core.st.lock().unwrap().alloc = Some(a.ok()?.cast()?); Ok(()) }
    fn GetAllocatorUsage(&self, id: u32, i: *mut u32, u: *mut MFSampleAllocatorUsage) -> Result<()> { unsafe { *i = id; *u = MFSampleAllocatorUsage_UsesProvidedAllocator; } Ok(()) }
}

// ---------- activator ----------
#[implement(IMFActivate)]
struct Activator { attrs: IMFAttributes, src: Mutex<Option<IMFMediaSourceEx>>, _a: Alive }
macro_rules! fwd { ($($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => { $(fwd!(@ $n($($a: $t),*) $(-> $r)?);)* };
    (@ $n:ident($($a:ident: $t:ty),*)) => { fn $n(&self, $($a: $t),*) -> Result<()> { unsafe { (self.attrs.vtable().$n)(self.attrs.as_raw(), $($a),*).ok() } } };
    (@ $n:ident($($a:ident: $t:ty),*) -> $r:ty) => { fn $n(&self, $($a: $t),*) -> Result<$r> { unsafe { let mut o: $r = std::mem::zeroed(); (self.attrs.vtable().$n)(self.attrs.as_raw(), $($a,)* &mut o).ok()?; Ok(o) } } } }
type G = *const GUID;
impl IMFAttributes_Impl for Activator_Impl {
    fwd! {
        GetItem(k: G, v: *mut PROPVARIANT); GetItemType(k: G) -> MF_ATTRIBUTE_TYPE; CompareItem(k: G, v: *const PROPVARIANT) -> BOOL;
        GetUINT32(k: G) -> u32; GetUINT64(k: G) -> u64; GetDouble(k: G) -> f64; GetGUID(k: G) -> GUID; GetStringLength(k: G) -> u32;
        GetString(k: G, p: PWSTR, c: u32, l: *mut u32); GetAllocatedString(k: G, p: *mut PWSTR, l: *mut u32); GetBlobSize(k: G) -> u32;
        GetBlob(k: G, p: *mut u8, c: u32, l: *mut u32); GetAllocatedBlob(k: G, p: *mut *mut u8, l: *mut u32); GetUnknown(k: G, r: G, p: *mut *mut c_void);
        SetItem(k: G, v: *const PROPVARIANT); DeleteItem(k: G); DeleteAllItems(); SetUINT32(k: G, v: u32); SetUINT64(k: G, v: u64); SetDouble(k: G, v: f64);
        SetGUID(k: G, v: G); SetBlob(k: G, p: *const u8, c: u32); LockStore(); UnlockStore(); GetCount() -> u32; GetItemByIndex(i: u32, k: *mut GUID, v: *mut PROPVARIANT);
    }
    fn Compare(&self, o: Ref<'_, IMFAttributes>, m: MF_ATTRIBUTES_MATCH_TYPE) -> Result<BOOL> { unsafe { self.attrs.Compare(o.as_ref(), m) } }
    fn SetString(&self, k: G, v: &PCWSTR) -> Result<()> { unsafe { self.attrs.SetString(k, *v) } }
    fn SetUnknown(&self, k: G, v: Ref<'_, IUnknown>) -> Result<()> { unsafe { self.attrs.SetUnknown(k, v.as_ref()) } }
    fn CopyAllItems(&self, d: Ref<'_, IMFAttributes>) -> Result<()> { unsafe { self.attrs.CopyAllItems(d.as_ref()) } }
}
impl IMFActivate_Impl for Activator_Impl {
    fn ActivateObject(&self, iid: G, out: *mut *mut c_void) -> Result<()> { unsafe {
        let mut g = self.src.lock().unwrap();
        if g.is_none() { who("activate"); let r = Source::create(&self.attrs); log(format!("ActivateObject ok={} {:?}", r.is_ok(), r.as_ref().err())); *g = Some(r?); }
        g.as_ref().unwrap().query(iid, out).ok()
    } }
    fn ShutdownObject(&self) -> Result<()> { Ok(()) }
    fn DetachObject(&self) -> Result<()> { *self.src.lock().unwrap() = None; Ok(()) }
}
#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, IUnknown>, iid: G, out: *mut *mut c_void) -> Result<()> { unsafe {
        if outer.is_some() { return err(CLASS_E_NOAGGREGATION); }
        let mut a = None; MFCreateAttributes(&mut a, 8)?; let attrs = a.unwrap();
        attrs.SetUINT32(&MF_VIRTUALCAMERA_PROVIDE_ASSOCIATED_CAMERA_SOURCES, 1)?; attrs.SetGUID(&MFT_TRANSFORM_CLSID_Attribute, &GUID::from_u128(CLSID))?;
        let o: IMFActivate = Activator { attrs, src: Mutex::new(None), _a: Alive::new() }.into();
        o.query(iid, out).ok()
    } }
    fn LockServer(&self, l: BOOL) -> Result<()> { OBJECTS.fetch_add(if l.as_bool() { 1 } else { -1 }, Ordering::SeqCst); Ok(()) }
}
#[no_mangle] extern "system" fn DllGetClassObject(c: G, iid: G, out: *mut *mut c_void) -> HRESULT { unsafe {
    if out.is_null() { return E_POINTER; } *out = null_mut();
    if *c != GUID::from_u128(CLSID) { return CLASS_E_CLASSNOTAVAILABLE; }
    let f: IClassFactory = Factory.into(); f.query(iid, out)
} }
#[no_mangle] extern "system" fn DllCanUnloadNow() -> HRESULT { if OBJECTS.load(Ordering::SeqCst) == 0 { S_OK } else { S_FALSE } }
#[no_mangle] extern "system" fn DllRegisterServer() -> HRESULT { unsafe {
    let mut m = HMODULE::default();
    if let Err(e) = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(DllRegisterServer as *const u16), &mut m) { return e.code(); }
    let mut b = [0u16; 1024]; let n = GetModuleFileNameW(Some(m), &mut b) as usize;
    let mut k = HKEY::default();
    let r = RegCreateKeyW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("Software\\Classes\\CLSID\\{CLSID_STR}\\InprocServer32")), &mut k);
    if r.is_err() { return r.to_hresult(); }
    let set = |name: PCWSTR, v: &[u16]| RegSetValueExW(k, name, None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2)));
    let a = set(PCWSTR::null(), &b[..n + 1]); let t: Vec<u16> = "Both\0".encode_utf16().collect(); let c = set(w!("ThreadingModel"), &t);
    let _ = RegCloseKey(k);
    if a.is_err() { a.to_hresult() } else { c.to_hresult() }
} }
#[no_mangle] extern "system" fn DllUnregisterServer() -> HRESULT { unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("Software\\Classes\\CLSID\\{CLSID_STR}"))).to_hresult() } }
