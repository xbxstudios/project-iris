//! The log: errors and key events in a small file that can be attached to a public issue. Only Iris's own messages get
//! in, and what could be secret is cut out of each one, whoever wrote it.
use crate::system;
use log::{LevelFilter, Log, Metadata, Record};
use std::{
    collections::HashMap,
    fs::{create_dir_all, metadata, rename, OpenOptions},
    io::{Result, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Then the file becomes the older half and a new one starts, so both together never take much more than twice this.
const MAX: u64 = 1 << 20;
/// Problems this close together are one problem, for example one in every picture.
const BURST: Duration = Duration::from_secs(1);
/// A problem that never stops is written this often.
const REMIND: Duration = Duration::from_secs(60);

/// In a folder of its own, away from the phones and certificates that nobody should attach by mistake.
pub fn path(data: &Path) -> PathBuf {
    data.join("logs").join("iris.log")
}

struct Seen {
    last: Instant,
    written: Instant,
    skipped: u32,
}
/// Which problems were there already.
#[derive(Default)]
struct Repeats(HashMap<String, Seen>);
impl Repeats {
    /// How many equal ones were left out before this one. `None` leaves this one out too.
    fn check(&mut self, text: &str, now: Instant) -> Option<u32> {
        if let Some(s) = self.0.get_mut(text) {
            let burst = now - s.last < BURST && now - s.written < REMIND;
            s.last = now;
            if burst {
                s.skipped += 1;
                return None;
            }
            s.written = now;
            return Some(std::mem::take(&mut s.skipped));
        }
        self.0.retain(|_, s| now - s.last < REMIND);
        self.0.insert(text.into(), Seen { last: now, written: now, skipped: 0 });
        Some(0)
    }
}

struct LogFile {
    file: PathBuf,
    max: u64,
    home: Option<String>,
    repeats: Mutex<Repeats>,
}
impl LogFile {
    fn new(file: PathBuf, max: u64) -> Self {
        let home = dirs::home_dir().map(|h| h.to_string_lossy().into_owned());
        Self { file, max, home, repeats: Default::default() }
    }
    /// Opened for every line, so the file may be deleted or moved at any time.
    fn write(&self, line: &str) -> Result<()> {
        if let Some(d) = self.file.parent() {
            create_dir_all(d)?;
        }
        if metadata(&self.file).is_ok_and(|m| m.len() + line.len() as u64 > self.max) {
            rename(&self.file, self.file.with_extension("old.log"))?;
        }
        OpenOptions::new().create(true).append(true).open(&self.file)?.write_all(line.as_bytes())
    }
}
impl Log for LogFile {
    fn enabled(&self, m: &Metadata) -> bool {
        // The app itself is `iris`, the other crates are `iris_core` and so on.
        let krate = m.target().split("::").next().unwrap_or_default();
        krate == "iris" || krate.starts_with("iris_")
    }
    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let mut text = clean(&r.args().to_string(), self.home.as_deref());
        // Held while writing, so lines of different threads stay whole.
        let mut repeats = self.repeats.lock().unwrap_or_else(|e| e.into_inner());
        if r.level() <= log::Level::Warn {
            match repeats.check(&text, Instant::now()) {
                None => return,
                Some(0) => {}
                Some(n) => text += &format!(" ({n} more like this)"),
            }
        }
        let line = format!("{} {:<5} {text}\n", system::stamp(), r.level());
        // Nobody can be told that the log itself fails.
        let _ = self.write(&line);
        if !cfg!(test) {
            let _ = std::io::stderr().write_all(line.as_bytes());
        }
    }
    fn flush(&self) {}
}

/// Letters and digits in one piece that look like a key or a code.
fn secret(s: &str) -> bool {
    let digit = s.chars().any(|c| c.is_ascii_digit());
    digit && (s.len() >= 24 || s.len() >= 16 && s.chars().all(|c| c.is_ascii_hexdigit()))
}
fn clean_word(w: &str) -> String {
    // The rest of an address can be a code, a key or a page that signs somebody in.
    if let Some((scheme, rest)) = w.split_once("://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let more = if host.len() < rest.len() { "/…" } else { "" };
        return format!("{scheme}://{}{more}", clean_word(host));
    }
    if w.contains('@') {
        return "…@…".into();
    }
    // The PC's and the network's name.
    if let Some(i) = w.to_ascii_lowercase().find(".ts.net") {
        return format!("….ts.net{}", &w[i + ".ts.net".len()..]);
    }
    let (mut out, mut rest) = (String::new(), w);
    while let Some(c) = rest.chars().next() {
        let n = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let (run, after) = rest.split_at(if n == 0 { c.len_utf8() } else { n });
        out += if secret(run) { "…" } else { run };
        rest = after;
    }
    out
}
/// One line without secrets, names of accounts and names of PCs.
fn clean(text: &str, home: Option<&str>) -> String {
    if text.contains("PRIVATE KEY") {
        return "(left out, it had a private key)".into();
    }
    let mut text = text.replace(|c: char| c.is_control(), " ");
    // As it is, and with the doubled backslashes of `{:?}`.
    for h in home.into_iter().filter(|h| h.len() > 1).flat_map(|h| [h.replace('\\', "\\\\"), h.into()]) {
        text = text.replace(&h, "~");
    }
    text.split(' ').map(clean_word).collect::<Vec<_>>().join(" ")
}

/// Call once, before anything can fail. From then on a crash of the program's own code is written down too.
pub fn start(data: &Path) {
    if log::set_boxed_logger(Box::new(LogFile::new(path(data), MAX))).is_err() {
        return;
    }
    log::set_max_level(LevelFilter::Info);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        log::error!("crash: {p}");
        before(p);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use iris_core::{feed, pairing::Access};

    fn log(l: &LogFile, target: &str, level: log::Level, text: &str) {
        l.log(&Record::builder().target(target).level(level).args(format_args!("{text}")).build());
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("iris-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn codes_and_keys_never_get_in() {
        let a = Access::open(None).unwrap();
        let (key, setup, token) = (feed::new_key(), a.issue_setup_token(0), a.issue_token(0).0);
        for s in [
            format!("can't open http://127.0.0.1:8481/{key}"),
            format!("The key is {key}."),
            format!("http://192.168.1.20:8480/start/{setup}#{token}"),
            format!("GET /ca/{setup}?x={token} failed"),
            format!("https://pc.tail1234.ts.net:8443/pair/{token}: refused"),
            format!("cookie=\"{key}{token}\""),
        ] {
            let c = clean(&s, None);
            assert!(![&key, &setup, &token].iter().any(|k| c.contains(&k[..])), "{c}");
        }
        let pem = "-----BEGIN PRIVATE KEY-----\nMIGHAgEAMBMGByqGSM49\n-----END PRIVATE KEY-----";
        assert!(!clean(pem, None).contains("MIGH"));
        assert_eq!(clean("sha256 47DEQpj8HBSa+/TImW5JCeuQeRkm5NMpJWZG3hSuFU=", None), "sha256 47DEQpj8HBSa+/…=");
    }
    #[test]
    fn names_of_accounts_and_pcs_never_get_in() {
        for (s, want) in [
            (r"C:\Users\Dana Fox\Videos\a.mp4 is gone", r"~\Videos\a.mp4 is gone"),
            (r#"Os("C:\\Users\\Dana Fox\\x")"#, r#"Os("~\\x")"#),
            ("no access for dana@example.com", "no access for …@…"),
            ("Tailscale said: pc.tail1234.ts.net: no", "Tailscale said: ….ts.net: no"),
            ("visit https://login.tailscale.com/a/1b2c3d", "visit https://login.tailscale.com/…"),
        ] {
            assert_eq!(clean(s, Some(r"C:\Users\Dana Fox")), want);
        }
    }
    #[test]
    fn useful_words_stay() {
        for s in [
            "recording: The parameter is incorrect. (0x80070057)",
            "port 8443 on 192.168.1.20 is not available",
            "MF_E_TRANSFORM_NEED_MORE_INPUT, 3840x2160 – Straße…",
            "graphics card: NVIDIA GeForce RTX 4070",
        ] {
            assert_eq!(clean(s, Some("/home/dana")), s);
        }
        assert_eq!(clean("a\r\nb", None), "a  b");
    }
    #[test]
    fn the_file_stays_small_and_keeps_the_newest() {
        let d = folder("size");
        let l = LogFile::new(path(&d), 1000);
        for i in 0..200 {
            log(&l, "iris::control", log::Level::Info, &format!("event {i}"));
        }
        let (new, old) = (path(&d), path(&d).with_file_name("iris.old.log"));
        let text = std::fs::read_to_string(&new).unwrap();
        assert!(text.ends_with("event 199\n"), "{text}");
        assert!([&new, &old].iter().all(|f| metadata(f).unwrap().len() <= 1000));
        assert_eq!(std::fs::read_dir(new.parent().unwrap()).unwrap().count(), 2);
        // Deleting it while the app runs is fine.
        std::fs::remove_dir_all(&d).unwrap();
        log(&l, "iris_media::rtc", log::Level::Error, "again");
        assert!(std::fs::read_to_string(&new).unwrap().contains(" ERROR again\n"));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn other_libraries_stay_out() {
        let d = folder("others");
        let l = LogFile::new(path(&d), MAX);
        log(&l, "tauri_plugin_updater", log::Level::Error, "x");
        assert!(!path(&d).exists());
    }
    #[test]
    fn a_problem_in_every_picture_is_written_once_a_minute() {
        let (mut r, t) = (Repeats::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(r.check("a", at(0)), Some(0));
        assert_eq!(r.check("b", at(10)), Some(0), "another problem in between");
        let written: Vec<_> = (1..=1900).filter_map(|i| r.check("a", at(i * 33))).collect();
        assert_eq!(written.len(), 1);
        assert!(written[0] > 1800);
        // Somebody tries the same thing again.
        assert!(r.check("b", at(5_000)).is_some());
    }
}
