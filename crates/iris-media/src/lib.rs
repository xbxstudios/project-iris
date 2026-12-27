//! Video: receives WebRTC from the phone, decodes on the GPU, applies the picture settings and shows the result.
//! What touches the system has a Windows file here and a Linux twin in `linux/` with the same functions.
#[cfg_attr(target_os = "linux", path = "linux/decode.rs")]
mod decode;
#[cfg_attr(target_os = "linux", path = "linux/engine.rs")]
mod engine;
mod glide;
#[cfg(target_os = "linux")]
#[path = "linux/gpu.rs"]
mod gpu;
mod look;
#[cfg_attr(target_os = "linux", path = "linux/record.rs")]
pub mod record;
mod recording;
mod rtc;
#[cfg_attr(target_os = "linux", path = "linux/stream.rs")]
mod stream;
#[cfg_attr(target_os = "linux", path = "linux/webcam.rs")]
pub mod webcam;

pub use engine::{Engine, Thumb};
#[cfg(target_os = "linux")]
pub use engine::{Preview, Screen};
pub use glide::{Glide, Place};
pub use look::{Look, View};
pub use rtc::{receive, Session, SessionEvent, Stats};
pub use stream::Output;

/// Call once per process, before anything else in this crate.
pub fn init() -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use windows::Win32::Media::{timeBeginPeriod, MediaFoundation::*};
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            timeBeginPeriod(1);
        }
    }
    #[cfg(target_os = "linux")]
    gstreamer::init()?;
    str0m::crypto::from_feature_flags().install_process_default();
    Ok(())
}
