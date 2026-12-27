//! Updates from GitHub releases. A new version is downloaded quietly and its signature checked against the key in
//! tauri.conf.json. It is installed only when the user asks for it, because that restarts the app and stops the camera.
use crate::control::Input;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_plugin_updater::{Error, Update, UpdaterExt};
use tokio::sync::mpsc::UnboundedSender;
use ts_rs::TS;

/// Launch is busy enough, so the first check waits.
pub const FIRST: Duration = Duration::from_secs(20);
pub const EVERY: Duration = Duration::from_secs(4 * 3600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "UpdateProblem")]
pub enum Problem {
    /** GitHub can't be reached, or the download broke off. */
    Offline,
    /** No release, or the repository is private. */
    NoRelease,
    /** Not signed with this app's key. It is thrown away. */
    Signature,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "is", rename_all = "camelCase")]
#[ts(rename = "Update")]
pub enum Status {
    /// A development build. An update would replace the installed app, not this one.
    Off,
    Idle,
    Checking,
    Latest,
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    Ready {
        version: String,
    },
    Installing {
        version: String,
    },
    Failed {
        problem: Problem,
    },
}
impl Status {
    /// Releases have no Linux package yet, so there would be nothing to find.
    pub fn start() -> Self {
        if cfg!(debug_assertions) || cfg!(target_os = "linux") {
            Status::Off
        } else {
            Status::Idle
        }
    }
    /// A finished download stays until it is installed.
    pub fn may_check(&self) -> bool {
        matches!(self, Status::Idle | Status::Latest | Status::Failed { .. })
    }
}
/// A download whose signature was right.
pub struct Ready {
    update: Update,
    bytes: Vec<u8>,
}
impl Ready {
    pub fn version(&self) -> String {
        self.update.version.clone()
    }
}

fn problem(e: &Error) -> Problem {
    match e {
        Error::Reqwest(_) | Error::Network(_) | Error::Io(_) => Problem::Offline,
        Error::ReleaseNotFound | Error::TargetNotFound(_) | Error::TargetsNotFound(_) | Error::Serialization(_) => {
            Problem::NoRelease
        }
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => Problem::Signature,
        _ => Problem::Other,
    }
}

pub fn check(app: AppHandle, tx: UnboundedSender<Input>) {
    tauri::async_runtime::spawn(async move {
        let _ = tx.send(match look(&app, &tx).await {
            Ok(Some(r)) => Input::UpdateReady(Box::new(r)),
            Ok(None) => Input::Update(Status::Latest),
            Err(e) => {
                log::error!("update: {e}");
                Input::Update(Status::Failed { problem: problem(&e) })
            }
        });
    });
}
async fn look(app: &AppHandle, tx: &UnboundedSender<Input>) -> Result<Option<Ready>, Error> {
    let Some(update) = app.updater_builder().installer_arg(crate::VISIBLE).build()?.check().await? else {
        return Ok(None);
    };
    let version = update.version.clone();
    let tell = |percent| {
        let _ = tx.send(Input::Update(Status::Downloading { version: version.clone(), percent }));
    };
    tell(None);
    let (mut got, mut told) = (0u64, Instant::now());
    // Checks the signature before it returns anything.
    let bytes = update
        .download(
            |n, all| {
                got += n as u64;
                if told.elapsed() > Duration::from_millis(200) {
                    told = Instant::now();
                    tell(percent(got, all));
                }
            },
            || {},
        )
        .await?;
    Ok(Some(Ready { update, bytes }))
}
fn percent(got: u64, all: Option<u64>) -> Option<u8> {
    all.filter(|a| *a > 0).map(|a| (got.min(a) * 100 / a) as u8)
}

/// Starts the installer, which closes this app and opens the new one. Only comes back if Windows refused to start it.
pub fn install(r: Box<Ready>, tx: UnboundedSender<Input>) {
    std::thread::spawn(move || {
        if let Err(e) = r.update.install(&r.bytes) {
            log::error!("update: {e}");
            let _ = tx.send(Input::UpdateRefused(r));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_resting_updater_checks() {
        for s in [Status::Idle, Status::Latest, Status::Failed { problem: Problem::Offline }] {
            assert!(s.may_check(), "{s:?}");
        }
        let version = || "1.0.0".to_string();
        for s in [
            Status::Off,
            Status::Checking,
            Status::Downloading { version: version(), percent: None },
            Status::Ready { version: version() },
            Status::Installing { version: version() },
        ] {
            assert!(!s.may_check(), "{s:?}");
        }
    }
    #[test]
    fn a_wrong_signature_is_not_mistaken_for_a_bad_connection() {
        assert_eq!(problem(&Error::MissingSignedVersion), Problem::Signature);
        assert_eq!(
            problem(&Error::SignedVersionMismatch { signed: "0.1.0".into(), announced: "0.2.0".into() }),
            Problem::Signature
        );
        assert_eq!(problem(&Error::ReleaseNotFound), Problem::NoRelease);
        assert_eq!(problem(&Error::Network("broke off".into())), Problem::Offline);
    }
    #[test]
    fn percent_stays_in_range() {
        assert_eq!(
            [percent(5, Some(10)), percent(20, Some(10)), percent(5, Some(0)), percent(5, None)],
            [Some(50), Some(100), None, None]
        );
    }
    /// Otherwise a build could ship that accepts unsigned or older packages.
    #[test]
    fn updates_must_be_signed_and_come_over_https() {
        let c: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let u = &c["plugins"]["updater"];
        assert!(u["pubkey"].as_str().is_some_and(|k| k.len() > 80));
        assert_eq!(u["requireSignedVersion"], true);
        assert!(u.get("dangerousInsecureTransportProtocol").is_none());
        assert!(u["endpoints"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e.as_str().unwrap().starts_with("https://github.com/")));
    }
}
