//! H.264 to GPU textures through the Media Foundation decoder in low-latency mode.
use crate::look::Color;
use anyhow::{anyhow, Result};
use std::{mem::ManuallyDrop, ptr::null_mut};
use windows::Win32::{Graphics::Direct3D11::*, Media::MediaFoundation::*, System::Com::CoTaskMemFree};
use windows_core::Interface;

/// For the thread that receives and decodes.
pub fn thread_init() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
}
/// Whether this error means the graphics device is gone.
pub fn lost(e: &anyhow::Error) -> bool {
    e.downcast_ref::<windows_core::Error>().is_some_and(|e| matches!(e.code().0 as u32, 0x887A0005..=0x887A0007))
}

/// A decoded picture that lives in the decoder's own texture array until the next frame.
pub struct Frame<'a> {
    pub texture: &'a ID3D11Texture2D,
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub color: Color,
}

pub struct Decoder {
    t: IMFTransform,
    _manager: IMFDXGIDeviceManager,
    size: (u32, u32),
    color: Color,
    n: i64,
}
// Used by one thread at a time.
unsafe impl Send for Decoder {}

fn find() -> Result<IMFTransform> {
    let i = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    unsafe {
        let (mut p, mut n) = (null_mut(), 0);
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_DECODER,
            MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
            Some(&i),
            None,
            &mut p,
            &mut n,
        )?;
        let mut first = None;
        if !p.is_null() {
            for a in std::slice::from_raw_parts_mut(p, n as usize) {
                let a = a.take();
                if first.is_none() {
                    first = a
                }
            }
            CoTaskMemFree(Some(p as _));
        }
        Ok(first.ok_or_else(|| anyhow!("Windows has no H.264 decoder installed"))?.ActivateObject()?)
    }
}

impl Decoder {
    pub fn new(dev: &ID3D11Device) -> Result<Self> {
        unsafe {
            let t = find()?;
            let (mut token, mut m) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut m)?;
            let m = m.unwrap();
            m.ResetDevice(dev, token)?;
            if let Ok(a) = t.GetAttributes() {
                a.SetUINT32(&MF_LOW_LATENCY, 1)?;
            }
            t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, m.as_raw() as usize)?;
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            mt.SetUINT64(&MF_MT_FRAME_SIZE, 1920 << 32 | 1080)?;
            mt.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32)?;
            t.SetInputType(0, &mt, 0)?;
            let mut s = Self { t, _manager: m, size: (0, 0), color: Color { bt601: false, full_range: false }, n: 0 };
            s.choose_output()?;
            s.t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            s.t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(s)
        }
    }

    fn choose_output(&mut self) -> Result<()> {
        unsafe {
            for i in 0.. {
                let t = self.t.GetOutputAvailableType(0, i)?;
                if t.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_NV12 {
                    continue;
                }
                self.t.SetOutputType(0, &t, 0)?;
                let f = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
                self.size = ((f >> 32) as u32, f as u32);
                // The visible picture, without the encoder's padding.
                let mut a = MFVideoArea::default();
                let raw = std::slice::from_raw_parts_mut(&mut a as *mut _ as *mut u8, size_of::<MFVideoArea>());
                if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, raw, None).is_ok() {
                    self.size = (a.Area.cx as u32, a.Area.cy as u32);
                }
                self.color = Color {
                    bt601: t.GetUINT32(&MF_MT_YUV_MATRIX).is_ok_and(|m| m == MFVideoTransferMatrix_BT601.0 as u32),
                    full_range: t
                        .GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE)
                        .is_ok_and(|r| r == MFNominalRange_0_255.0 as u32),
                };
                return Ok(());
            }
            unreachable!()
        }
    }

    /// Feeds one access unit and hands over every picture that comes out.
    pub fn feed(&mut self, data: &[u8], mut each: impl FnMut(Frame) -> Result<()>) -> Result<()> {
        unsafe {
            let b = MFCreateMemoryBuffer(data.len() as u32)?;
            let mut p = null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            b.Unlock()?;
            b.SetCurrentLength(data.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(self.n * 166_667)?;
            self.n += 1;
            self.t.ProcessInput(0, &s, 0)?;
            loop {
                let mut out = [MFT_OUTPUT_DATA_BUFFER::default()];
                let r = self.t.ProcessOutput(0, &mut out, &mut 0);
                let [o] = out;
                let sample = ManuallyDrop::into_inner(o.pSample);
                drop(ManuallyDrop::into_inner(o.pEvents));
                match r {
                    Ok(()) => {
                        let dx: IMFDXGIBuffer = sample
                            .ok_or_else(|| anyhow!("decoder returned no picture"))?
                            .GetBufferByIndex(0)?
                            .cast()?;
                        let mut p = null_mut();
                        dx.GetResource(&ID3D11Texture2D::IID, &mut p)?;
                        let texture = ID3D11Texture2D::from_raw(p);
                        each(Frame {
                            texture: &texture,
                            index: dx.GetSubresourceIndex()?,
                            width: self.size.0,
                            height: self.size.1,
                            color: self.color,
                        })?;
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.choose_output()?,
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                    Err(e) => return Err(e.into()),
                }
            }
        }
    }
}
