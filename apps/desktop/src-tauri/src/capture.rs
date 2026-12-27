//! Where recordings and snapshots go, and what the interface may know about them.
use crate::system;
use iris_core::APP_NAME;
use iris_media::record::{self, Largest, Plan, Quality};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// Recording stops here, while there is still room to finish the file.
pub const FULL: u64 = 400 << 20;
/// Less than this many seconds of space left is worth a warning.
const LOW_SECS: u64 = 600;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Recording {
    #[default]
    Off,
    On,
    /** Waits for the phone. */
    Paused,
    Saving,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SnapshotKind {
    #[default]
    Png,
    Jpeg,
}
/// What the user chose for recordings and snapshots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(rename = "CaptureChoice")]
pub struct Choice {
    pub quality: Quality,
    pub largest: Largest,
    pub snapshots: SnapshotKind,
}
impl Choice {
    pub fn plan(&self, fps: u32) -> Plan {
        Plan { fps, quality: self.quality, largest: self.largest }
    }
}

/// Bytes for a minute of recording in each quality.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Minute {
    small: u64,
    standard: u64,
    high: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub recording: Recording,
    pub seconds: u64,
    pub folder: String,
    /// Seconds of recording that still fit, in the size the camera has now.
    pub room: Option<u64>,
    pub low: bool,
    pub choice: Choice,
    /// The size a recording would get now, and what a minute of it needs.
    pub size: Option<(u32, u32)>,
    pub minute: Option<Minute>,
    /// Name of the newest file, and how many there were since the start, so the interface notices each one.
    pub saved: Option<String>,
    pub count: u32,
}

pub fn folder(chosen: &Option<PathBuf>, fallback: &Path) -> PathBuf {
    // Test runs keep their files to themselves.
    if std::env::var_os("IRIS_DATA").is_some() && chosen.is_none() {
        return fallback.join("captures");
    }
    chosen.clone().or_else(|| system::videos().map(|v| v.join(APP_NAME))).unwrap_or_else(|| fallback.join("captures"))
}
/// A name nobody has used yet, also not for a recording that is still being written. Windows allows no colons in names,
/// and dots look like file extensions, so the time gets dashes.
pub fn free_name(folder: &Path, stamp: &str, kind: &str) -> PathBuf {
    let taken =
        |s: &str| ["mp4", "png", "jpg", "recording.mp4"].iter().any(|e| folder.join(format!("{s}.{e}")).exists());
    let base = format!("{APP_NAME} {}", stamp.replace(':', "-"));
    let name = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base} ({n})"))).find(|s| !taken(s)).unwrap();
    folder.join(format!("{name}.{kind}"))
}
/// How long the disk lasts: nothing when it can't be asked.
pub fn room(folder: &Path, picture: (u32, u32), plan: Plan) -> Option<u64> {
    // Before the first recording the folder does not exist, but the disk does.
    let at = folder.ancestors().find(|p| p.exists())?;
    Some(record::free(at)?.saturating_sub(FULL) * 8 / plan.bitrate(picture) as u64)
}
pub fn minute(picture: (u32, u32), plan: Plan) -> Minute {
    let bytes = |quality| Plan { quality, ..plan }.bitrate(picture) as u64 * 60 / 8;
    Minute { small: bytes(Quality::Small), standard: bytes(Quality::Standard), high: bytes(Quality::High) }
}
pub fn low(room: Option<u64>) -> bool {
    room.is_some_and(|r| r < LOW_SECS)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_never_overwrite() {
        let d = std::env::temp_dir().join(format!("iris-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let n = |k| free_name(&d, "2026-12-27 10:00:00", k).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(n("mp4"), format!("{APP_NAME} 2026-12-27 10-00-00.mp4"));
        std::fs::write(d.join(format!("{APP_NAME} 2026-12-27 10-00-00.recording.mp4")), b"x").unwrap();
        assert_eq!(n("mp4"), format!("{APP_NAME} 2026-12-27 10-00-00 (2).mp4"));
        std::fs::write(d.join(n("png")), b"x").unwrap();
        assert_eq!(n("png"), format!("{APP_NAME} 2026-12-27 10-00-00 (3).png"));
        std::fs::write(d.join(n("jpg")), b"x").unwrap();
        assert_eq!(n("mp4"), format!("{APP_NAME} 2026-12-27 10-00-00 (4).mp4"));
        assert!(room(&d.join("not/there"), (1920, 1080), Plan::new(30)).is_some());
        std::fs::remove_dir_all(d).unwrap();
        assert!(low(Some(599)) && !low(Some(600)) && !low(None));
    }
    #[test]
    fn a_minute_needs_what_its_quality_says() {
        let m = minute((1920, 1080), Plan::new(30));
        assert_eq!([m.small, m.standard, m.high].map(|b| b / 1_000_000), [46, 93, 186]);
    }
}
