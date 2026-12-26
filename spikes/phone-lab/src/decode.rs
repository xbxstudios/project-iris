//! Low-latency GPU decode through the Media Foundation decoder. Reads luma back only so the spike can measure it.
use anyhow::{anyhow, Result};
use std::ptr::null_mut;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*}, Media::MediaFoundation::*, System::Com::CoTaskMemFree}};

pub struct Decoder { t: IMFTransform, dev: ID3D11Device, ctx: ID3D11DeviceContext, stage: Option<(ID3D11Texture2D, u32, u32)>, _m: IMFDXGIDeviceManager, pub size: (u32, u32), pub gpu: bool, n: i64, subtype: GUID }
pub struct Luma<'a> { pub data: &'a [u8], pub stride: usize, pub w: usize, pub h: usize }

pub fn find(subtype: GUID) -> Result<IMFTransform> { unsafe {
    let i = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: subtype };
    let (mut p, mut n) = (null_mut(), 0);
    MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&i), None, &mut p, &mut n)?;
    let mut first = None;
    if n > 0 { for a in std::slice::from_raw_parts_mut(p, n as usize) { let a = a.take(); if first.is_none() { first = a; } } CoTaskMemFree(Some(p as _)); }
    Ok(first.ok_or(anyhow!("no decoder installed"))?.ActivateObject()?)
} }
impl Decoder {
    pub fn new(hevc: bool) -> Result<Self> { unsafe {
        let subtype = if hevc { MFVideoFormat_HEVC } else { MFVideoFormat_H264 };
        let t = find(subtype)?;
        let (mut d, mut c) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
        let (dev, ctx) = (d.unwrap(), c.unwrap());
        let _ = ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let (mut tok, mut m) = (0, None); MFCreateDXGIDeviceManager(&mut tok, &mut m)?; let m = m.unwrap(); m.ResetDevice(&dev, tok)?;
        if let Ok(a) = t.GetAttributes() { a.SetUINT32(&MF_LOW_LATENCY, 1)?; }
        let gpu = t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, m.as_raw() as usize).is_ok();
        let mt = MFCreateMediaType()?;
        mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; mt.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        mt.SetUINT64(&MF_MT_FRAME_SIZE, 1920 << 32 | 1080)?; mt.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32)?;
        t.SetInputType(0, &mt, 0)?;
        let mut s = Decoder { t, dev, ctx, stage: None, _m: m, size: (0, 0), gpu, n: 0, subtype };
        s.pick()?;
        s.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?; s.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        Ok(s)
    } }
    fn pick(&mut self) -> Result<()> { unsafe {
        for i in 0.. { let t = self.t.GetOutputAvailableType(0, i)?; if t.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 {
            self.t.SetOutputType(0, &t, 0)?; let f = t.GetUINT64(&MF_MT_FRAME_SIZE)?; self.size = ((f >> 32) as u32, f as u32);
            let mut a = MFVideoArea::default(); // the visible picture, without encoder padding
            if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, std::slice::from_raw_parts_mut(&mut a as *mut _ as *mut u8, size_of::<MFVideoArea>()), None).is_ok() { self.size = (a.Area.cx as u32, a.Area.cy as u32); }
            return Ok(()); } }
        unreachable!()
    } }
    pub fn feed(&mut self, data: &[u8], mut f: impl FnMut(Luma)) -> Result<usize> { unsafe {
        let b = MFCreateMemoryBuffer(data.len() as u32)?; let mut p = null_mut(); b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len()); b.Unlock()?; b.SetCurrentLength(data.len() as u32)?;
        let s = MFCreateSample()?; s.AddBuffer(&b)?; s.SetSampleTime(self.n * 166_667)?; self.n += 1;
        self.t.ProcessInput(0, &s, 0)?;
        let mut out = 0;
        loop {
            let info = self.t.GetOutputStreamInfo(0)?;
            let mut o = MFT_OUTPUT_DATA_BUFFER::default();
            if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 { let s = MFCreateSample()?; s.AddBuffer(&MFCreateMemoryBuffer(info.cbSize)?)?; o.pSample = std::mem::ManuallyDrop::new(Some(s)); }
            let mut arr = [o]; let mut st = 0;
            let r = self.t.ProcessOutput(0, &mut arr, &mut st);
            let [o] = arr; let smp = std::mem::ManuallyDrop::into_inner(o.pSample); drop(std::mem::ManuallyDrop::into_inner(o.pEvents));
            match r {
                Ok(()) => { out += 1; self.luma(&smp.unwrap(), &mut f)?; }
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.pick()?,
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(out),
                Err(e) => return Err(e.into()),
            }
        }
    } }
    fn luma(&mut self, s: &IMFSample, f: &mut impl FnMut(Luma)) -> Result<()> { unsafe {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let b = s.GetBufferByIndex(0)?;
        if let Ok(dx) = b.cast::<IMFDXGIBuffer>() {
            let mut p = null_mut(); dx.GetResource(&ID3D11Texture2D::IID, &mut p)?; let t = ID3D11Texture2D::from_raw(p); let sub = dx.GetSubresourceIndex()?;
            let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d);
            if self.stage.as_ref().map(|x| (x.1, x.2)) != Some((d.Width, d.Height)) {
                let mut x = None; self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: d.Width, Height: d.Height, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 }, None, Some(&mut x))?;
                self.stage = Some((x.unwrap(), d.Width, d.Height));
            }
            let st = &self.stage.as_ref().unwrap().0;
            self.ctx.CopySubresourceRegion(st, 0, 0, 0, 0, &t, sub, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            f(Luma { data: std::slice::from_raw_parts(m.pData as _, m.RowPitch as usize * h), stride: m.RowPitch as usize, w, h });
            self.ctx.Unmap(st, 0);
        } else {
            self.gpu = false; let (mut p, mut l) = (null_mut(), 0); b.Lock(&mut p, None, Some(&mut l))?;
            f(Luma { data: std::slice::from_raw_parts(p, l as usize), stride: w, w, h }); b.Unlock()?;
        }
        Ok(())
    } }
    pub fn name(&self) -> &'static str { if self.subtype == MFVideoFormat_HEVC { "HEVC" } else { "H264" } }
}
