//! Video: receives WebRTC from the phone, decodes on the GPU, applies the picture settings and shows the result.
mod decode;
mod engine;
mod look;
pub mod record;
mod rtc;
pub mod webcam;

pub use engine::{Engine, Place, Thumb};
pub use look::{Look, View};
pub use rtc::{receive, Session, SessionEvent, Stats};

/// Call once per process, before anything else in this crate.
pub fn init() -> anyhow::Result<()> {
    use windows::Win32::Media::{timeBeginPeriod, MediaFoundation::*};
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL)?; timeBeginPeriod(1); }
    str0m::crypto::from_feature_flags().install_process_default();
    Ok(())
}
