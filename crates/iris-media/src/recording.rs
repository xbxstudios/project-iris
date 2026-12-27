//! The parts of recording that are the same on every system: times, names, and completing files.
use crate::record::{free, move_to, readable, repack};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

pub(crate) const SECOND: i64 = 10_000_000;
/// A longer silence means the camera paused. The recording leaves it out.
const GAP: i64 = SECOND;
const PART: &str = ".recording.mp4";

#[derive(Debug)]
pub enum RecordEvent {
    /** Another second is in the file. */
    Seconds(u64),
    /** The recording is complete, or ended by a problem. */
    Done(Result<PathBuf>),
}
pub(crate) type Notify = Box<dyn Fn(RecordEvent) + Send>;

/// Bits per second. Generous, because the picture was compressed once already.
pub(crate) fn bitrate((w, h): (u32, u32), fps: u32) -> u32 {
    ((w as u64 * h as u64 * fps as u64 / 5) as u32).clamp(8_000_000, 80_000_000)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Small,
    #[default]
    Standard,
    High,
}
/// The most lines a recording gets. A smaller picture stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Largest {
    /** The size of the live picture. */
    #[default]
    Full,
    P1080,
    P720,
}

/// How a recording is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub fps: u32,
    pub quality: Quality,
    pub largest: Largest,
}
impl Plan {
    /// What everybody gets who chose nothing.
    pub fn new(fps: u32) -> Self {
        Self { fps, quality: Quality::default(), largest: Largest::default() }
    }
    /// The file's size for this picture. The short side counts, so an upright picture keeps as much detail as a wide one.
    pub fn size(&self, (w, h): (u32, u32)) -> (u32, u32) {
        let short = w.min(h);
        let most = match self.largest {
            Largest::Full => short,
            Largest::P1080 => 1080,
            Largest::P720 => 720,
        };
        if short <= most {
            return (w & !1, h & !1);
        }
        // Encoders need even sizes.
        let scale = |v: u32| (v as f64 * most as f64 / short as f64 / 2.0).round() as u32 * 2;
        (scale(w), scale(h))
    }
    /// Bits per second for this picture.
    pub fn bitrate(&self, picture: (u32, u32)) -> u32 {
        let standard = bitrate(self.size(picture), self.fps);
        match self.quality {
            Quality::Small => standard / 2,
            Quality::Standard => standard,
            Quality::High => (standard * 2).min(120_000_000),
        }
    }
}

/// Turns the camera's own times into recording times. They are steadier than arrival over Wi-Fi, but start anew with every
/// connection. A long step or one backwards therefore counts as a single frame, which also leaves out pauses.
#[derive(Default)]
pub(crate) struct Clock {
    camera: Option<i64>,
    time: i64,
}
impl Clock {
    pub fn at(&mut self, camera: i64, frame: i64) -> i64 {
        if let Some(before) = self.camera.replace(camera) {
            let step = camera - before;
            self.time += if step > 0 && step <= GAP { step } else { frame };
        }
        self.time
    }
}

pub(crate) fn part(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}{PART}", path.file_stem().unwrap_or_default().to_string_lossy()))
}

/// Repacks the crash-safe file. If there is no room or it fails, the crash-safe file itself becomes the result.
pub(crate) fn finish(path: &Path, damaged: bool) -> Result<PathBuf> {
    let (part, tmp) = (part(path), path.with_extension("saving"));
    let size = std::fs::metadata(&part).context("the recording is gone")?.len();
    let room = path.parent().and_then(free).is_none_or(|f| f > size + (200 << 20));
    let done = if room { repack(&part, &tmp, damaged) } else { Err(anyhow::anyhow!("no room")) };
    match done.and_then(|_| Ok(move_to(&tmp, path)?)) {
        Ok(()) => {
            let _ = std::fs::remove_file(&part);
            return Ok(path.into());
        }
        Err(e) => log::warn!("the recording stays in its crash-safe form: {e:#}"),
    }
    let _ = std::fs::remove_file(&tmp);
    move_to(&part, path).context("the recording could not be renamed")?;
    Ok(path.into())
}

/// Completes recordings that a crash or power cut left behind. Only touches files this module named.
pub fn rescue(folder: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(d) = std::fs::read_dir(folder) else { return vec![] };
    d.flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let stem = name.strip_suffix(PART).filter(|s| s.starts_with(prefix))?;
            let path = folder.join(format!("{stem}.mp4"));
            if path.exists() {
                return None;
            }
            // Without a single whole picture there is nothing to save. The file stays, in case somebody wants to try.
            if !readable(&f.path()) {
                return None;
            }
            finish(&path, true).map_err(|e| log::error!("a recording could not be rescued: {e:#}")).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pauses_are_left_out_and_time_never_stands_still() {
        let (mut c, f) = (Clock::default(), SECOND / 30);
        let ms = 10_000;
        assert_eq!([c.at(5_000 * ms, f), c.at(5_033 * ms, f), c.at(5_066 * ms, f)], [0, 33 * ms, 66 * ms]);
        assert_eq!(c.at(25_066 * ms, f), 66 * ms + f, "20 seconds without the phone");
        assert_eq!(c.at(25_666 * ms, f), 666 * ms + f, "a short hitch stays");
        assert_eq!(c.at(100 * ms, f), 666 * ms + 2 * f, "a new connection counts from its own start");
        assert_eq!(c.at(100 * ms, f), 666 * ms + 3 * f);
    }
    #[test]
    fn a_recording_can_be_smaller_but_never_larger() {
        let size = |largest, picture| Plan { largest, ..Plan::new(30) }.size(picture);
        assert_eq!(size(Largest::Full, (3840, 2160)), (3840, 2160));
        assert_eq!(size(Largest::Full, (1081, 607)), (1080, 606));
        assert_eq!(size(Largest::P1080, (3840, 2160)), (1920, 1080));
        assert_eq!(size(Largest::P1080, (2160, 3840)), (1080, 1920));
        assert_eq!(size(Largest::P1080, (2160, 2160)), (1080, 1080));
        assert_eq!(size(Largest::P1080, (1280, 720)), (1280, 720));
        assert_eq!(size(Largest::P720, (1920, 1080)), (1280, 720));
        assert_eq!(size(Largest::P720, (1917, 1080)), (1278, 720));
    }
    #[test]
    fn quality_changes_the_bitrate_and_the_smaller_size_counts() {
        let bits = |quality, largest| Plan { fps: 60, quality, largest }.bitrate((3840, 2160)) / 1_000_000;
        assert_eq!([Quality::Small, Quality::Standard, Quality::High].map(|q| bits(q, Largest::Full)), [40, 80, 120]);
        assert_eq!([Quality::Small, Quality::Standard, Quality::High].map(|q| bits(q, Largest::P1080)), [12, 24, 49]);
        assert_eq!(Plan::new(30).bitrate((1920, 1080)), bitrate((1920, 1080), 30), "nothing chosen, nothing changed");
    }
    #[test]
    fn bitrate_grows_with_the_picture() {
        assert_eq!(
            [bitrate((1280, 720), 30), bitrate((1920, 1080), 30), bitrate((3840, 2160), 30), bitrate((3840, 2160), 60)],
            [8_000_000, 12_441_600, 49_766_400, 80_000_000]
        );
    }
}
