//! Receives the phone's video over WebRTC. One thread per session owns everything and decodes as frames complete.
use crate::Engine;
use anyhow::{anyhow, ensure, Result};
use serde::Serialize;
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
use str0m::{
    change::SdpOffer,
    media::KeyframeRequestKind,
    net::{Protocol, Receive},
    Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig,
};
use ts_rs::TS;

/// Measured on this PC once a second.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub kbps: u32,
    /// Time from the first packet of a frame to that frame being drawn.
    pub receive_ms: f64,
    pub rtt_ms: Option<f64>,
    pub loss_percent: f64,
    /// "local" or "tailscale".
    pub path: String,
}

#[derive(Debug)]
pub enum SessionEvent {
    /// The first picture is on screen.
    Picture,
    Stats(Stats),
    Problem(String),
    Ended,
}

/// Dropping it ends the session.
pub struct Session(Arc<AtomicBool>);
impl Drop for Session {
    fn drop(&mut self) {
        self.0.store(true, Relaxed)
    }
}

/// Packets waiting longer than this mean that drawing can't keep up. Then pictures are only decoded, so the delay never grows.
const BEHIND: Duration = Duration::from_millis(80);
/// But the picture still moves this often.
const AT_LEAST: Duration = Duration::from_millis(250);
const SILENCE: Duration = Duration::from_secs(6);
type Packet = (Instant, SocketAddr, SocketAddr, Vec<u8>);
type Notify = Box<dyn Fn(SessionEvent) + Send>;

/// Answers a WebRTC offer and starts receiving on the given private addresses.
pub fn receive(sdp: &str, ips: &[Ipv4Addr], engine: Arc<Engine>, notify: Notify) -> Result<(String, Session)> {
    ensure!(!ips.is_empty(), "no network address to receive on");
    let offer = SdpOffer::from_sdp_string(sdp).map_err(|e| anyhow!("unusable offer: {e}"))?;
    let mut cfg = RtcConfig::new().clear_codecs().set_stats_interval(Some(Duration::from_secs(1)));
    // The profiles browsers use, advertised at level 5.2 so the phone is not held to 720p. High profile first.
    for (pt, rtx, id) in
        [(114, 115, 0x640c34u32), (96, 97, 0x640034), (123, 119, 0x4d0034), (108, 109, 0x42e034), (127, 121, 0x420034)]
    {
        cfg.codec_config().add_h264(pt.into(), Some(rtx.into()), true, id);
    }
    let mut rtc = cfg.build(Instant::now());
    let stop = Arc::new(AtomicBool::new(false));
    let session = Session(stop.clone());
    let (tx, rx) = mpsc::sync_channel::<Packet>(8192);
    let mut socks = vec![];
    for ip in ips {
        let s = Arc::new(UdpSocket::bind((*ip, 0))?);
        let me = s.local_addr()?;
        rtc.add_local_candidate(Candidate::host(me, "udp")?);
        s.set_read_timeout(Some(Duration::from_millis(250)))?;
        let (r, tx, stop) = (s.clone(), tx.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut b = [0u8; 2048];
            while !stop.load(Relaxed) {
                if let Ok((n, from)) = r.recv_from(&mut b) {
                    let _ = tx.try_send((Instant::now(), from, me, b[..n].to_vec()));
                }
            }
        });
        socks.push((me, s));
    }
    let answer = rtc.sdp_api().accept_offer(offer)?.to_sdp_string();
    std::thread::Builder::new().name("video".into()).spawn(move || {
        crate::decode::thread_init();
        if let Err(e) = run(rtc, &socks, &rx, &engine, &notify, &stop) {
            notify(SessionEvent::Problem(format!("{e:#}")));
        }
        stop.store(true, Relaxed);
        notify(SessionEvent::Ended);
    })?;
    Ok((answer, session))
}

#[derive(Default)]
struct Second {
    frames: u32,
    bytes: usize,
    delay: f64,
}

fn run(
    mut rtc: Rtc,
    socks: &[(SocketAddr, Arc<UdpSocket>)],
    rx: &mpsc::Receiver<Packet>,
    engine: &Engine,
    notify: &Notify,
    stop: &AtomicBool,
) -> Result<()> {
    let mut dec = engine.decoder()?;
    let (mut tick, start, mut asked, mut heard) = (Instant::now(), Instant::now(), Instant::now(), Instant::now());
    let (mut w, mut st, mut turned, mut shown) = (Second::default(), Stats::default(), 0, false);
    let mut drew = Instant::now();
    while !stop.load(Relaxed) {
        let until = match rtc.poll_output()? {
            Output::Transmit(t) => {
                if let Some(s) = socks.iter().find(|s| s.0 == t.source) {
                    let _ = s.1.send_to(&t.contents, t.destination);
                }
                continue;
            }
            Output::Event(e) => {
                match e {
                    Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                        log::warn!("the video connection broke off");
                        return Ok(());
                    }
                    Event::PeerStats(p) => {
                        if let Some(c) = p.selected_candidate_pair {
                            st.path = if matches!(c.remote.addr.ip(), IpAddr::V4(v) if v.octets()[0] == 100) {
                                "tailscale"
                            } else {
                                "local"
                            }
                            .into();
                        }
                        st.rtt_ms = p.rtt.map(|r| r.as_secs_f64() * 1e3).or(st.rtt_ms);
                    }
                    Event::MediaIngressStats(s) => st.loss_percent = s.loss.unwrap_or(0.0) as f64 * 100.0,
                    Event::MediaData(d) => {
                        // `heard` is when the packet arrived that completed this picture.
                        let skip = shown && heard.elapsed() > BEHIND && drew.elapsed() < AT_LEAST;
                        if !skip {
                            w.frames += 1;
                        }
                        w.bytes += d.data.len();
                        if let Some(o) = d.ext_vals.video_orientation {
                            turned = o as i32;
                        }
                        let (mut bad, time) = (!d.contiguous, (d.time.as_seconds() * 1e7) as i64);
                        let drawn = dec.feed(&d.data, |f| {
                            (st.width, st.height) = (f.width, f.height);
                            if skip {
                                return Ok(());
                            }
                            engine.frame(&f, turned, time)?;
                            drew = Instant::now();
                            if !std::mem::replace(&mut shown, true) {
                                notify(SessionEvent::Picture);
                            }
                            Ok(())
                        });
                        if let Err(e) = drawn {
                            // Damaged data is repaired by the next keyframe. A lost graphics device is not.
                            if crate::decode::lost(&e) {
                                return Err(e);
                            }
                            log::warn!("a picture could not be decoded: {e:#}");
                            bad = true;
                        }
                        if !skip {
                            w.delay += d.network_time.elapsed().as_secs_f64() * 1e3;
                        }
                        // Asking too often makes the sender's bitrate collapse, and the first keyframe comes on its own.
                        if (bad || (!shown && start.elapsed() > Duration::from_secs(2)))
                            && asked.elapsed() > Duration::from_millis(400)
                        {
                            if let Some(mut x) = rtc.writer(d.mid) {
                                let _ = x.request_keyframe(d.rid, KeyframeRequestKind::Pli);
                            }
                            asked = Instant::now();
                        }
                    }
                    _ => {}
                }
                continue;
            }
            Output::Timeout(t) => t,
        };
        if tick.elapsed() >= Duration::from_secs(1) {
            let s = tick.elapsed().as_secs_f64();
            (st.fps, st.kbps) = (w.frames as f64 / s, (w.bytes as f64 * 8.0 / s / 1e3) as u32);
            st.receive_ms = if w.frames > 0 { w.delay / w.frames as f64 } else { 0.0 };
            notify(SessionEvent::Stats(st.clone()));
            (w, tick) = (Second::default(), Instant::now());
        }
        if heard.elapsed() > SILENCE {
            log::warn!("no video arrived for {} seconds", SILENCE.as_secs());
            return Ok(());
        }
        match rx.recv_timeout(until.saturating_duration_since(Instant::now()).min(Duration::from_millis(100))) {
            Ok((at, from, me, b)) => {
                heard = at;
                if let Ok(c) = b.as_slice().try_into() {
                    let i = Input::Receive(
                        at,
                        Receive { proto: Protocol::Udp, source: from, destination: me, contents: c },
                    );
                    if rtc.accepts(&i) {
                        rtc.handle_input(i)?;
                    }
                }
            }
            Err(_) => rtc.handle_input(Input::Timeout(Instant::now()))?,
        }
    }
    rtc.disconnect();
    Ok(())
}
