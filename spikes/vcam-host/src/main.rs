//! Throwaway spike: creates the virtual camera, feeds it timestamped frames, and reads it back like a client app.
#[path = "../../shared.rs"]
mod shared;
use shared::*;
use anyhow::{anyhow, bail, Result};
use std::{sync::atomic::*, time::*};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}}, Media::{*, MediaFoundation::*},
    Security::{Authorization::*, *}, System::{Com::*, Memory::*, SystemInformation::*, Threading::*}}};

struct Link { ptr: *mut u8, evt: HANDLE }
impl Link { fn ctl(&self) -> &Ctl { unsafe { &*(self.ptr as *const Ctl) } } }
fn link() -> Result<Link> { unsafe {
    let m = OpenFileMappingW(FILE_MAP_READ.0 | FILE_MAP_WRITE.0, false, &HSTRING::from(CTL_NAME))?;
    let v = MapViewOfFile(m, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, CTL_BYTES);
    if v.Value.is_null() { bail!("map: {:?}", Error::from_win32()); }
    Ok(Link { ptr: v.Value as _, evt: OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(EVT_NAME))? })
} }
struct Tex { ctx: ID3D11DeviceContext, t: Vec<(ID3D11Texture2D, IDXGIKeyedMutex)>, _h: Vec<HANDLE> }
fn textures() -> Result<Tex> { unsafe {
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
    let d = d.unwrap();
    // Only the signed-in user and the camera service may open the frames.
    let mut sd = PSECURITY_DESCRIPTOR::default();
    ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:(A;;GA;;;OW)(A;;GA;;;SY)(A;;GA;;;LS)"), SDDL_REVISION_1, &mut sd, None)?;
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
    let desc = D3D11_TEXTURE2D_DESC { Width: W, Height: H, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32, CPUAccessFlags: 0, MiscFlags: (D3D11_RESOURCE_MISC_SHARED_NTHANDLE | D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX).0 as u32 };
    let (mut t, mut hs) = (vec![], vec![]);
    for i in 0..SLOTS {
        let mut x = None; d.CreateTexture2D(&desc, None, Some(&mut x))?; let x = x.unwrap();
        hs.push(x.cast::<IDXGIResource1>()?.CreateSharedHandle(Some(&sa), DXGI_SHARED_RESOURCE_READ.0 | DXGI_SHARED_RESOURCE_WRITE.0, &HSTRING::from(format!("{TEX_NAME}{i}")))?);
        let k = x.cast()?; t.push((x, k));
    }
    Ok(Tex { ctx: c.unwrap(), t, _h: hs })
} }

fn create(mode: u32, fps: u32, secs: u64, idle: u64) -> Result<()> { unsafe {
    // Evidence for why the service side owns the section.
    match CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 4096, w!("Global\\IrisSpike.PrivTest")) { Ok(_) => println!("app CAN create Global sections"), Err(e) => println!("app cannot create Global sections: {e}") }
    let cam = MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, MFVirtualCameraLifetime_Session, MFVirtualCameraAccess_CurrentUser, w!("Iris Spike Camera"), &HSTRING::from(CLSID_STR), None)?;
    println!("MFCreateVirtualCamera ok (unelevated)");
    cam.Start(None)?; println!("Start ok");
    let tex = if mode == 2 { Some(textures()?) } else { None };
    if tex.is_some() { println!("named Global textures created ok"); }
    let gen = GetTickCount(); let mut y = vec![128u8; NV12_LEN]; for r in 0..H as usize { for c in 0..W as usize { y[r * W as usize + c] = (r / 8 + c / 8) as u8; } }
    let (t0, mut l, mut n, mut wrote, mut slip) = (Instant::now(), None::<Link>, 0u64, 0u64, 0);
    let mut cost = vec![];
    while t0.elapsed().as_secs() < secs {
        if l.is_none() { l = link().ok(); if let Some(l) = &l { println!("t+{:.1}s linked to source pid={} session={}", t0.elapsed().as_secs_f32(), l.ctl().src_pid.load(Ordering::Relaxed), l.ctl().src_session.load(Ordering::Relaxed)); } }
        let quiet = t0.elapsed().as_secs() < idle; // producer silent: source must show its placeholder
        if let (Some(l), false) = (&l, quiet) {
            let slot = (n % SLOTS as u64) as usize;
            let c0 = Instant::now();
            draw_code(&mut y, W as usize, W as usize, now_ms());
            let mut ok = true;
            match &tex {
                Some(x) => { let (t, k) = &x.t[slot];
                    if (k.vtable().AcquireSync)(k.as_raw(), 0, 4) == S_OK { x.ctx.UpdateSubresource(t, 0, None, y.as_ptr() as _, W, 0); let _ = k.ReleaseSync(0); x.ctx.Flush(); } else { ok = false; slip += 1; } }
                None => std::ptr::copy_nonoverlapping(y.as_ptr(), l.ptr.add(slot_offset(slot)), NV12_LEN),
            }
            if ok { let c = l.ctl(); c.generation.store(gen, Ordering::Release); c.mode.store(mode, Ordering::Release); c.latest.store(slot as u32, Ordering::Release);
                c.producer_beat.store(GetTickCount64(), Ordering::Release); c.seq.fetch_add(1, Ordering::Release); let _ = SetEvent(l.evt); wrote += 1; cost.push(c0.elapsed().as_secs_f64() * 1e3); }
        }
        n += 1;
        let next = t0 + Duration::from_secs_f64(n as f64 / fps as f64);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    println!("produced={wrote} slot_busy={slip} write_ms {}", summary(&mut cost));
    if let Some(l) = &l { let c = l.ctl(); println!("source: delivered={} placeholders={} gpu_copies={} cpu_copies={} last_hr={:#x}", c.delivered.load(Ordering::Relaxed), c.placeholders.load(Ordering::Relaxed), c.gpu_copies.load(Ordering::Relaxed), c.cpu_copies.load(Ordering::Relaxed), c.last_hr.load(Ordering::Relaxed)); }
    cam.Remove()?; println!("camera removed"); Ok(())
} }

fn read(fps: u32, secs: u64, gpu: bool) -> Result<()> { unsafe {
    let mut a = None; MFCreateAttributes(&mut a, 2)?; let a = a.unwrap();
    a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
    let (mut p, mut n) = (std::ptr::null_mut(), 0); MFEnumDeviceSources(&a, &mut p, &mut n)?;
    let mut found = None;
    for d in std::slice::from_raw_parts_mut(p, n as usize) { let d = d.take().unwrap(); let (mut s, mut l) = (PWSTR::null(), 0); d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut l)?;
        let name = s.to_string()?; println!("camera: {name}"); if name.contains("Iris Spike") { found = Some(d); } }
    let act = found.ok_or(anyhow!("Iris Spike Camera not found"))?;
    if std::env::var("SHARE").is_ok() { act.SetUINT32(&GUID::from_u128(0x44d1a9bc_2999_4238_ae43_0730ceb2ab1b), 1)?; }
    let src: IMFMediaSource = act.ActivateObject()?;
    let mut ra = None; MFCreateAttributes(&mut ra, 2)?; let ra = ra.unwrap(); ra.SetUINT32(&MF_LOW_LATENCY, 1)?;
    let mut mgr = None;
    if gpu { let mut d = None; D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
        let d = d.unwrap(); let _ = d.GetImmediateContext()?.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); let mut tok = 0; MFCreateDXGIDeviceManager(&mut tok, &mut mgr)?; let m = mgr.as_ref().unwrap(); m.ResetDevice(&d, tok)?; ra.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, m)?; println!("client: GPU"); } else { println!("client: CPU"); }
    let r = MFCreateSourceReaderFromMediaSource(&src, &ra)?;
    const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let mut i = 0; let mut pick = None;
    while let Ok(t) = r.GetNativeMediaType(V, i) { let f = t.GetUINT64(&MF_MT_FRAME_RATE)?; let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?; let g = t.GetGUID(&MF_MT_SUBTYPE)?;
        println!("  type {i}: {}x{} @{} {}", s >> 32, s & 0xffffffff, (f >> 32) / (f & 0xffffffff), if g == MFVideoFormat_NV12 { "NV12".into() } else { format!("{g:?}") });
        if (f >> 32) / (f & 0xffffffff) == fps as u64 && g == MFVideoFormat_NV12 && pick.is_none() { pick = Some(t); } i += 1; }
    r.SetCurrentMediaType(V, None, &pick.ok_or(anyhow!("no matching type"))?)?;
    let (t0, mut lat, mut gaps, mut dup, mut plain, mut last, mut prev) = (Instant::now(), vec![], vec![], 0, 0, 0u32, None::<Instant>);
    while t0.elapsed().as_secs() < secs {
        let (mut fl, mut ts, mut s) = (0, 0, None); r.ReadSample(V, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut s))?;
        if fl & MF_SOURCE_READERF_ERROR.0 as u32 != 0 { bail!("stream error"); }
        let Some(s) = s else { continue };
        let b = s.ConvertToContiguousBuffer()?; let (mut q, mut len) = (std::ptr::null_mut(), 0); b.Lock(&mut q, None, Some(&mut len))?;
        let now = now_ms(); let y = std::slice::from_raw_parts(q, len as usize);
        match read_code(y, W as usize, W as usize, H as usize) { Some(ms) => { if ms == last { dup += 1 } else { lat.push(now.wrapping_sub(ms) as f64) } last = ms; } None => plain += 1 }
        b.Unlock()?; if let Some(p) = prev { gaps.push(p.elapsed().as_secs_f64() * 1e3); } prev = Some(Instant::now());
    }
    let total = gaps.len() + 1;
    println!("read {total} frames = {:.1} fps; placeholder={plain} repeated={dup}\nlatency_ms {}\ninterval_ms {}", total as f64 / secs as f64, summary(&mut lat), summary(&mut gaps));
    let _ = src.Shutdown(); Ok(())
} }

fn main() -> Result<()> { unsafe {
    let a: Vec<String> = std::env::args().collect(); let g = |i: usize, d: u64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; MFStartup(MF_VERSION, MFSTARTUP_FULL)?; timeBeginPeriod(1);
    match a.get(1).map(|s| s.as_str()) { Some("cpu") => create(1, g(2, 30) as u32, g(3, 20), g(4, 0)), Some("gpu") => create(2, g(2, 30) as u32, g(3, 20), g(4, 0)), Some("read") => read(g(2, 30) as u32, g(3, 10), a.get(4).is_some()), _ => bail!("cpu|gpu|read [fps] [secs] [idle secs]") }
} }
