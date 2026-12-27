//! What the log says about the running app: whatever changed between two states that matters for finding a problem.
//! It picks every field by hand, because the state also holds codes, the feed's key and the names of phones.
use super::state::UiState;
use crate::updater::Status as Update;
use iris_core::{phase::Phase, tailscale};
use log::Level;

fn update(s: &Update) -> String {
    match s {
        // Its progress would fill the log.
        Update::Downloading { version, .. } => format!("downloading {version}"),
        s => format!("{s:?}"),
    }
}
fn tailscale(s: &Option<tailscale::Status>) -> &'static str {
    match s {
        None => "not asked",
        Some(tailscale::Status::NotInstalled) => "not installed",
        Some(tailscale::Status::SignedOut) => "signed out",
        Some(tailscale::Status::Stopped) => "stopped",
        Some(tailscale::Status::NoHttps { .. }) => "no HTTPS certificates",
        Some(tailscale::Status::Ready { .. }) => "ready",
    }
}

pub(super) fn news(old: &UiState, new: &UiState) -> Vec<(Level, String)> {
    let mut all = vec![];
    let mut event = |changed: bool, text: String| {
        if changed {
            all.push((Level::Info, text))
        }
    };
    // A weak connection comes and goes, and still shows the picture.
    let phase = |s: &UiState| if s.phase == Phase::Weak { Phase::Live } else { s.phase };
    event(phase(old) != phase(new), format!("phone: {:?}", phase(new)));
    if let (true, Some((w, h))) = (old.picture != new.picture, new.picture) {
        event(true, format!("picture: {w}x{h}"));
    }
    event(old.capture.recording != new.capture.recording, format!("recording: {:?}", new.capture.recording));
    event(old.capture.count != new.capture.count, "a recording or snapshot was saved".into());
    let on = |b: bool| if b { "on" } else { "off" };
    event(old.feed.is_some() != new.feed.is_some(), format!("OBS feed: {}", on(new.feed.is_some())));
    event(old.feed_watched != new.feed_watched, format!("OBS feed watched: {}", new.feed_watched));
    event(old.webcam.status != new.webcam.status, format!("webcam: {:?}", new.webcam.status));
    event(old.webcam.in_use != new.webcam.in_use, format!("webcam in use: {}", new.webcam.in_use));
    let ways = |s: &UiState| format!("Tailscale {}, home network {}", on(s.use_tailscale), on(s.use_local));
    event(ways(old) != ways(new), format!("connections: {}", ways(new)));
    let (was, is) = (tailscale(&old.tailscale), tailscale(&new.tailscale));
    event(was != is, format!("Tailscale: {is}"));
    event(old.tray != new.tray, format!("tray: {}", on(new.tray)));
    event(old.firewall_blocks != new.firewall_blocks, format!("firewall blocks: {}", new.firewall_blocks));
    event(update(&old.update) != update(&new.update), format!("update: {}", update(&new.update)));
    for (was, is) in [(&old.problem, &new.problem), (&old.webcam.problem, &new.webcam.problem)] {
        if let (true, Some(p)) = (was != is, is) {
            all.push((Level::Error, p.clone()))
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{capture::Recording, control::settings::Via, control::state::Code};
    use iris_core::pairing::Device;

    fn texts(old: &UiState, new: &UiState) -> Vec<String> {
        news(old, new).into_iter().map(|(_, t)| t).collect()
    }
    #[test]
    fn says_what_changed_and_nothing_else() {
        let old = UiState::default();
        assert!(news(&old, &old.clone()).is_empty());
        let mut new = UiState { phase: Phase::Live, picture: Some((1920, 1080)), ..old.clone() };
        new.capture.recording = Recording::On;
        assert_eq!(texts(&old, &new), ["phone: Live", "picture: 1920x1080", "recording: On"]);
        let weak = UiState { phase: Phase::Weak, ..new.clone() };
        assert!(news(&new, &weak).is_empty());
    }
    #[test]
    fn every_problem_on_screen_is_an_error() {
        let old = UiState::default();
        let mut new = UiState { problem: Some("The disk is full.".into()), ..old.clone() };
        new.webcam.problem = Some("no camera".into());
        let want = [(Level::Error, "The disk is full.".into()), (Level::Error, "no camera".into())];
        assert_eq!(news(&old, &new), want);
        assert!(news(&new, &old).is_empty(), "it went away");
    }
    #[test]
    fn a_download_is_one_event() {
        let at = |percent| UiState {
            update: Update::Downloading { version: "0.2.0".into(), percent },
            ..Default::default()
        };
        assert!(news(&at(None), &at(Some(40))).is_empty());
    }
    #[test]
    fn codes_and_names_stay_out() {
        let old = UiState::default();
        let new = UiState {
            code: Some(Code { url: "SECRET".into(), qr: "SECRET".into(), via: Via::Local, expires: 0 }),
            feed: Some("http://127.0.0.1:8481/SECRET".into()),
            devices: vec![Device { id: "SECRET".into(), name: "SECRET".into(), added: 0, last_seen: 0 }],
            connected: Some("SECRET".into()),
            tailscale: Some(tailscale::Status::NoHttps { name: "SECRET".into(), phone: false }),
            ..old.clone()
        };
        let all = texts(&old, &new).join("\n");
        assert!(all.contains("OBS feed: on") && !all.contains("SECRET"), "{all}");
    }
}
