//! Recording and snapshots of the finished picture. The engine draws each frame into an NV12 texture and a thread of its
//! own hands it to the hardware encoder. While recording, the file is a fragmented MP4, which stays readable if the app or
//! the PC stops. Afterwards it is repacked, without encoding again, into the plain MP4 every editor opens.
use crate::recording::{finish, part, Clock, Notify, SECOND};
pub use crate::recording::{rescue, Largest, Plan, Quality, RecordEvent};
use anyhow::{bail, ensure, Context, Result};
use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::null_mut,
    sync::mpsc::{sync_channel, Receiver, SyncSender},
};
use windows::Win32::{
    Foundation::GENERIC_WRITE,
    Graphics::{Direct3D11::*, Imaging::*},
    Media::MediaFoundation::*,
    Storage::FileSystem::{GetDiskFreeSpaceExW, MoveFileExW, MOVEFILE_WRITE_THROUGH},
    System::Com::*,
};
use windows_core::{Interface, GUID, HSTRING, PCWSTR};

thread_local! { /// Tests can pretend this PC has no hardware encoder.
pub(crate) static SOFTWARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

struct Job {
    sample: IMFSample,
}
unsafe impl Send for Job {}
struct Sink {
    w: IMFSinkWriter,
    stream: u32,
    _manager: IMFDXGIDeviceManager,
}
unsafe impl Send for Sink {}

/// Held by the engine. Dropping it ends the recording, and the thread finishes the file.
pub(crate) struct Recording {
    tx: SyncSender<Job>,
    frames: IMFVideoSampleAllocatorEx,
    pub size: (u32, u32),
    clock: Clock,
    frame: i64,
    _manager: IMFDXGIDeviceManager,
}

pub(crate) fn video(subtype: &GUID, (w, h): (u32, u32), fps: u32) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        Ok(t)
    }
}
/// NV12 textures that the engine draws into and an encoder reads.
pub(crate) fn textures(m: &IMFDXGIDeviceManager, raw: &IMFMediaType) -> Result<IMFVideoSampleAllocatorEx> {
    unsafe {
        let mut p = null_mut();
        MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut p)?;
        let frames = IMFVideoSampleAllocatorEx::from_raw(p);
        frames.SetDirectXManager(m)?;
        let mut a = None;
        MFCreateAttributes(&mut a, 2)?;
        let a = a.unwrap();
        a.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
        let set = |bind: i32| {
            a.SetUINT32(&MF_SA_D3D11_BINDFLAGS, bind as u32)?;
            frames.InitializeSampleAllocatorEx(4, 16, &a, raw)
        };
        set(D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0).or_else(|_| set(D3D11_BIND_RENDER_TARGET.0))?;
        Ok(frames)
    }
}
/// Draws one frame with `draw`. `None` while every texture is still in use.
pub(crate) fn drawn(
    frames: &IMFVideoSampleAllocatorEx,
    size: (u32, u32),
    time: i64,
    length: i64,
    draw: impl FnOnce(&ID3D11Texture2D, u32) -> Result<()>,
) -> Result<Option<IMFSample>> {
    unsafe {
        let Ok(sample) = frames.AllocateSample() else { return Ok(None) };
        let b = sample.GetBufferByIndex(0)?;
        let dx: IMFDXGIBuffer = b.cast()?;
        let mut p = null_mut();
        dx.GetResource(&ID3D11Texture2D::IID, &mut p)?;
        draw(&ID3D11Texture2D::from_raw(p), dx.GetSubresourceIndex()?)?;
        b.SetCurrentLength(size.0 * size.1 * 3 / 2)?;
        sample.SetSampleTime(time)?;
        sample.SetSampleDuration(length)?;
        Ok(Some(sample))
    }
}
fn writer(
    path: &Path,
    container: &GUID,
    more: impl FnOnce(&IMFAttributes) -> windows_core::Result<()>,
) -> Result<IMFSinkWriter> {
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 4)?;
        let a = a.unwrap();
        a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, container)?;
        more(&a)?;
        Ok(MFCreateSinkWriterFromURL(&HSTRING::from(path), None, &a)?)
    }
}

impl Recording {
    pub fn start(dev: &ID3D11Device, path: &Path, picture: (u32, u32), plan: Plan, notify: Notify) -> Result<Self> {
        let (size, fps, bits) = (plan.size(picture), plan.fps, plan.bitrate(picture));
        ensure!(size.0 >= 64 && size.1 >= 64, "the picture is too small to record");
        let half = part(path);
        unsafe {
            let (mut token, mut m) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut m)?;
            let m = m.unwrap();
            m.ResetDevice(dev, token)?;
            let raw = video(&MFVideoFormat_NV12, size, fps)?;
            let open = |hardware: bool, in_order: bool| -> Result<Sink> {
                let w = writer(&half, &MFTranscodeContainerType_FMPEG4, |a| {
                    a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hardware as u32)?;
                    if hardware {
                        a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &m)?;
                    }
                    Ok(())
                })?;
                let out = video(&MFVideoFormat_H264, size, fps)?;
                out.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
                out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
                // A fragment starts at a full picture, so this is also what a crash can cost.
                out.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, fps * 2)?;
                let stream = w.AddStream(&out)?;
                let mut a = None;
                MFCreateAttributes(&mut a, 1)?;
                let a = a.unwrap();
                if in_order {
                    // Windows' own encoder otherwise stores pictures out of order (B-frames), and gets their times wrong
                    // when they arrive unevenly.
                    a.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0)?;
                }
                w.SetInputMediaType(stream, &raw, &a)?;
                w.BeginWriting()?;
                Ok(Sink { w, stream, _manager: m.clone() })
            };
            // Some PCs have no usable hardware encoder. Windows' own one is slower but always there.
            let sink = if cfg!(test) && SOFTWARE.get() {
                open(false, true)
            } else {
                // A hardware encoder may not know the setting.
                open(true, true).or_else(|_| open(true, false)).or_else(|_| open(false, true))
            }
            .context("Windows can’t encode video of this size")?;
            let frames = textures(&m, &raw)?;
            let (tx, rx) = sync_channel(8);
            let path = path.to_owned();
            std::thread::Builder::new().name("recording".into()).spawn(move || {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let r = write(sink, rx, &notify).and_then(|any| {
                    if any {
                        finish(&path, false)
                    } else {
                        let _ = std::fs::remove_file(part(&path));
                        bail!("No video arrived, so nothing was recorded.")
                    }
                });
                notify(RecordEvent::Done(r));
            })?;
            Ok(Self { tx, frames, size, clock: Clock::default(), frame: SECOND / fps as i64, _manager: m })
        }
    }
    /// Draws one frame with `draw`. If the disk or the encoder can't keep up, it leaves the frame out instead of holding up the preview.
    /// `false` once the recording broke off.
    pub fn frame(&mut self, camera: i64, draw: impl FnOnce(&ID3D11Texture2D, u32) -> Result<()>) -> Result<bool> {
        let time = self.clock.at(camera, self.frame);
        let Some(sample) = drawn(&self.frames, self.size, time, self.frame, draw)? else { return Ok(true) };
        Ok(!matches!(self.tx.try_send(Job { sample }), Err(std::sync::mpsc::TrySendError::Disconnected(_))))
    }
}

fn write(s: Sink, rx: Receiver<Job>, notify: &Notify) -> Result<bool> {
    let (mut told, mut any, mut broken) = (0, false, None);
    for j in rx {
        unsafe {
            if let Err(e) = s.w.WriteSample(s.stream, &j.sample) {
                broken = Some(e);
                break;
            }
            any = true;
            let secs = (j.sample.GetSampleTime()? / SECOND) as u64;
            if secs != told {
                told = secs;
                notify(RecordEvent::Seconds(secs));
            }
        }
    }
    let end = unsafe { s.w.Finalize() };
    if !any {
        return Ok(false);
    }
    // What was written before the problem is still good, so the file is finished either way.
    if let Some(e) = broken {
        log::error!("recording broke off: {e}");
    } else {
        end?;
    }
    Ok(true)
}

pub(crate) fn move_to(a: &Path, b: &Path) -> windows_core::Result<()> {
    unsafe { MoveFileExW(&HSTRING::from(a), &HSTRING::from(b), MOVEFILE_WRITE_THROUGH) }
}

pub(crate) fn repack(from: &Path, to: &Path, damaged: bool) -> Result<()> {
    unsafe {
        let r = MFCreateSourceReaderFromURL(&HSTRING::from(from), None)?;
        let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = r.GetNativeMediaType(v, 0)?;
        r.SetCurrentMediaType(v, None, &t)?;
        let w = writer(to, &MFTranscodeContainerType_MPEG4, |a| a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1))?;
        let s = w.AddStream(&t)?;
        w.SetInputMediaType(s, &t, None)?;
        w.BeginWriting()?;
        let mut n = 0u32;
        loop {
            let (mut flags, mut at, mut x) = (0, 0, None);
            let read = r.ReadSample(v, 0, None, Some(&mut flags), Some(&mut at), Some(&mut x));
            // A file cut off in the middle ends at the last picture that is whole.
            if damaged && n > 0 && (read.is_err() || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0) {
                break;
            }
            read?;
            ensure!(flags & MF_SOURCE_READERF_ERROR.0 as u32 == 0, "the recording can’t be read back");
            if let Some(x) = x {
                w.WriteSample(s, &x)?;
                n += 1;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        ensure!(n > 0, "the recording is empty");
        Ok(w.Finalize()?)
    }
}

/// Whether the file has at least its description, so something in it can be saved.
pub(crate) fn readable(f: &Path) -> bool {
    unsafe { MFCreateSourceReaderFromURL(&HSTRING::from(f), None) }.is_ok()
}

/// Bytes this user may still write there.
pub fn free(folder: &Path) -> Option<u64> {
    let mut n = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut n), None, None) }.ok()?;
    Some(n)
}

/// Saves BGRA rows as a PNG.
pub fn save_png(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<()> {
    save(path, &GUID_ContainerFormatPng, w, h, bgra)
}
/// Saves BGRA rows as a JPEG, which is much smaller than a PNG.
pub fn save_jpeg(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<()> {
    save(path, &GUID_ContainerFormatJpeg, w, h, bgra)
}
fn save(path: &Path, format: &GUID, w: u32, h: u32, bgra: &[u8]) -> Result<()> {
    // Opaque, so no program shows it see-through.
    let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    std::thread::scope(|s| {
        s.spawn(|| unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let r = (|| -> Result<()> {
                let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
                let s = f.CreateStream()?;
                s.InitializeFromFilename(PCWSTR(name.as_ptr()), GENERIC_WRITE.0)?;
                let e = f.CreateEncoder(format, std::ptr::null())?;
                e.Initialize(&s, WICBitmapEncoderNoCache)?;
                let mut frame = None;
                e.CreateNewFrame(&mut frame, null_mut())?;
                let frame = frame.unwrap();
                frame.Initialize(None)?;
                frame.SetSize(w, h)?;
                let mut format = GUID_WICPixelFormat24bppBGR;
                frame.SetPixelFormat(&mut format)?;
                ensure!(format == GUID_WICPixelFormat24bppBGR, "unexpected picture format");
                frame.WritePixels(h, w * 3, &rgb)?;
                frame.Commit()?;
                Ok(e.Commit()?)
            })();
            CoUninitialize();
            r
        })
        .join()
        .unwrap()
    })
}
