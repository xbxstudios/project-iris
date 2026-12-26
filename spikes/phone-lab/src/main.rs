//! Throwaway spike: HTTPS both ways, iPhone probe, WebRTC receive in Rust, GPU decode, latency measurement.
#[path = "../../shared.rs"]
mod shared;
mod certs; mod decode;
use anyhow::Result;
use axum::{body::Bytes, extract::{ws::*, *}, http::{header, StatusCode}, middleware, response::*, routing::*, Router};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{collections::VecDeque, io::Write, net::*, sync::{*, atomic::*}, time::*};
use str0m::{change::SdpOffer, format::Codec, media::*, net::{Protocol, Receive}, Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig};

struct App { token: String, ips: Vec<Ipv4Addr>, flips: Mutex<VecDeque<(u32, bool)>>, relay: tokio::sync::broadcast::Sender<(u64, String)>, ca: Vec<u8>, out: std::path::PathBuf, run: AtomicU64, nflips: AtomicU64 }
type A = Arc<App>;
fn save(a: &App, kind: &str, v: &Value) { let _ = std::fs::create_dir_all(&a.out); if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(a.out.join(format!("{kind}.jsonl"))) { let _ = writeln!(f, "{v}"); } }

async fn guard(State(a): State<A>, r: Request, next: middleware::Next) -> Response {
    let q = r.uri().query().unwrap_or("");
    if q.split('&').any(|p| p.strip_prefix("k=") == Some(&a.token)) { next.run(r).await } else { StatusCode::FORBIDDEN.into_response() }
}
async fn offer(State(a): State<A>, Query(q): Query<std::collections::HashMap<String, String>>, b: Bytes) -> Result<Json<Value>, (StatusCode, String)> {
    start(a, q.get("label").cloned().unwrap_or_default(), &b).map(Json).map_err(|e| { println!("offer failed: {e:?}"); (StatusCode::BAD_REQUEST, e.to_string()) })
}
fn start(a: A, label: String, b: &[u8]) -> Result<Value> {
    let offer: SdpOffer = serde_json::from_slice(b)?;
    let mut cfg = RtcConfig::new().clear_codecs().set_stats_interval(Some(Duration::from_secs(1)));
    let c = cfg.codec_config();
    // Same profiles browsers use, but advertising level 5.2 so senders are not held to 720p.
    for (pt, rtx, id) in [(114, 115, 0x640c34u32), (108, 109, 0x42e034), (127, 121, 0x420034), (123, 119, 0x4d0034), (96, 97, 0x640034)] { c.add_h264(pt.into(), Some(rtx.into()), true, id); }
    c.enable_h265(true);
    let mut rtc = cfg.build(Instant::now());
    let (tx, rx) = mpsc::sync_channel::<(Instant, SocketAddr, SocketAddr, Vec<u8>)>(8192);
    let stop = Arc::new(AtomicBool::new(false)); let mut socks = vec![];
    for ip in &a.ips {
        let s = Arc::new(UdpSocket::bind((*ip, 0))?); let me = s.local_addr()?; rtc.add_local_candidate(Candidate::host(me, "udp")?);
        s.set_read_timeout(Some(Duration::from_millis(300)))?; let (r, tx, stop) = (s.clone(), tx.clone(), stop.clone());
        std::thread::spawn(move || { let mut b = [0u8; 2048]; while !stop.load(Ordering::Relaxed) { if let Ok((n, from)) = r.recv_from(&mut b) { let _ = tx.try_send((Instant::now(), from, me, b[..n].to_vec())); } } });
        socks.push((me, s));
    }
    let answer = rtc.sdp_api().accept_offer(offer)?; let v = serde_json::to_value(&answer)?;
    let id = a.run.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || { let r = run(&a, id, &label, rtc, socks, rx); stop.store(true, Ordering::Relaxed); if let Err(e) = r { println!("[{id}] ended: {e:?}"); } });
    Ok(v)
}
#[derive(Default)] struct Win { frames: u32, decoded: u32, bytes: usize, gaps: u32, lat: Vec<f64>, asm: Vec<f64>, dec: Vec<f64>, iv: Vec<f64>, flash: Vec<f64> }
fn run(a: &App, id: u64, label: &str, mut rtc: Rtc, socks: Vec<(SocketAddr, Arc<UdpSocket>)>, rx: mpsc::Receiver<(Instant, SocketAddr, SocketAddr, Vec<u8>)>) -> Result<()> {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let (mut dec, mut failed): (Option<decode::Decoder>, bool) = (None, false); let mut w = Win::default(); let mut all = Win::default();
    let (mut tick, t0, mut last_kf, mut last_out, mut size) = (Instant::now(), Instant::now(), Instant::now(), None::<Instant>, (0, 0));
    let (mut path, mut rtt, mut loss, mut jit, mut codec) = (String::new(), 0.0, 0.0, 0.0, "?");
    let (mut lo, mut hi, mut state) = (255f64, 0f64, None::<bool>);
    let mut last_rx = Instant::now(); let mut seen = false; let (mut dark, mut bright) = (255f64, 0f64); let flips0 = a.nflips.load(Ordering::Relaxed);
    let r = loop {
        let to = match rtc.poll_output()? {
            Output::Transmit(t) => { if let Some(s) = socks.iter().find(|s| s.0 == t.source) { let _ = s.1.send_to(&t.contents, t.destination); } continue }
            Output::Event(e) => { match e {
                Event::IceConnectionStateChange(IceConnectionState::Disconnected) => break "disconnected",
                Event::PeerStats(p) => { if let Some(c) = p.selected_candidate_pair { let r = c.remote.addr.ip(); path = match r { IpAddr::V4(v) if a.ips.contains(&v) => "same-pc", IpAddr::V4(v) if v.octets()[0] == 100 => "tailscale", _ => "lan" }.into(); } if let Some(x) = p.rtt { rtt = x.as_secs_f64() * 1e3; } }
                Event::MediaIngressStats(s) => { if let Some(l) = s.loss { loss = l as f64 * 100.0; } jit = s.jitter as f64 / 90.0; }
                Event::MediaData(d) => {
                    let hevc = d.params.spec().codec == Codec::H265; codec = if hevc { "HEVC" } else { "H264" }; seen = true;
                    let now = Instant::now(); w.frames += 1; w.bytes += d.data.len(); w.asm.push((now - d.network_time).as_secs_f64() * 1e3);
                    if !d.contiguous { w.gaps += 1; }
                    if (!d.contiguous || (all.decoded + w.decoded == 0 && !failed && t0.elapsed() > Duration::from_secs(2))) && last_kf.elapsed() > Duration::from_millis(400) { if let Some(mut x) = rtc.writer(d.mid) { let _ = x.request_keyframe(d.rid, KeyframeRequestKind::Pli); } last_kf = now; }
                    if dec.is_none() && !failed { match decode::Decoder::new(hevc) { Ok(x) => { println!("[{id}] decoder {} gpu={}", x.name(), x.gpu); dec = Some(x) } Err(e) => { println!("[{id}] {codec} decoder: {e}"); failed = true } } }
                    if let Some(x) = dec.as_mut() {
                        let r = x.feed(&d.data, |l| {
                            let t = shared::now_ms();
                            if let Some(ms) = shared::read_code(l.data, l.stride, l.w, l.h) { let v = t.wrapping_sub(ms); if v < 5000 { w.lat.push(v as f64); } }
                            // Real-camera latency: when does the picture follow the flashing screen?
                            let (mut sum, mut n) = (0u64, 0u64); for y in (l.h / 4..l.h * 3 / 4).step_by(24) { for x in (l.w / 4..l.w * 3 / 4).step_by(24) { sum += l.data[y * l.stride + x] as u64; n += 1; } }
                            let m = sum as f64 / n as f64; dark = dark.min(m); bright = bright.max(m); lo = (lo + 0.15).min(m); hi = (hi - 0.15).max(m);
                            if hi - lo > 40.0 { let s = m > (hi + lo) / 2.0; if state.replace(s) == Some(!s) { if let Some(f) = a.flips.lock().unwrap().iter().rev().find(|f| f.1 == s) { let v = t.wrapping_sub(f.0); if v < 1000 { w.flash.push(v as f64); } } } }
                        });
                        match r { Ok(n) => w.decoded += n as u32, Err(e) => println!("[{id}] decode: {e}") }
                        size = x.size; w.dec.push(now.elapsed().as_secs_f64() * 1e3);
                    }
                    if let Some(l) = last_out { w.iv.push((now - l).as_secs_f64() * 1e3); } last_out = Some(now);
                }
                _ => {} } continue }
            Output::Timeout(t) => t,
        };
        if tick.elapsed() >= Duration::from_secs(2) {
            let s = tick.elapsed().as_secs_f64(); tick = Instant::now();
            if seen { let v = json!({"run": id, "label": label, "t": t0.elapsed().as_secs(), "path": path, "codec": codec, "size": format!("{}x{}", size.0, size.1), "fps_rx": (w.frames as f64 / s * 10.0).round() / 10.0, "fps_decoded": (w.decoded as f64 / s * 10.0).round() / 10.0, "mbps": (w.bytes as f64 * 8.0 / s / 1e5).round() / 10.0, "rtt_ms": (rtt * 10f64).round() / 10.0, "loss_pct": loss, "jitter_ms": jit, "gaps": w.gaps});
                println!("{v}"); save(a, "stream", &v); }
            macro_rules! mv { ($($f:ident)*) => { $(all.$f.append(&mut w.$f);)* } } mv!(lat asm dec iv flash); all.frames += w.frames; all.decoded += w.decoded; all.gaps += w.gaps; w = Win::default();
            // Leave the bitrate ramp-up out of the summary.
            if t0.elapsed() < Duration::from_millis(5500) { let (f, d) = (all.frames, all.decoded); all = Win { frames: f, decoded: d, ..Default::default() }; }
        }
        if last_rx.elapsed() > Duration::from_secs(6) { break "silent for 6 s"; }
        let wait = to.saturating_duration_since(Instant::now()).min(Duration::from_millis(100));
        match rx.recv_timeout(wait) {
            Ok((at, from, me, b)) => { last_rx = at; if let Ok(c) = b.as_slice().try_into() { let i = Input::Receive(at, Receive { proto: Protocol::Udp, source: from, destination: me, contents: c }); if rtc.accepts(&i) { rtc.handle_input(i)?; } } }
            Err(_) => rtc.handle_input(Input::Timeout(Instant::now()))?,
        }
    };
    for (x, y) in [(&mut all.lat, &mut w.lat), (&mut all.asm, &mut w.asm), (&mut all.dec, &mut w.dec), (&mut all.iv, &mut w.iv), (&mut all.flash, &mut w.flash)] { x.append(y); }
    let v = json!({"run": id, "label": label, "end": r, "screen_flips": a.nflips.load(Ordering::Relaxed) - flips0, "brightness_range": format!("{dark:.0}-{bright:.0}"), "secs": t0.elapsed().as_secs(), "path": path, "codec": codec, "size": format!("{}x{}", size.0, size.1), "frames": all.frames + w.frames, "decoded": all.decoded + w.decoded, "gaps": all.gaps + w.gaps,
        "assemble_ms": shared::summary(&mut all.asm), "decode_and_readback_ms": shared::summary(&mut all.dec), "arrival_interval_ms": shared::summary(&mut all.iv), "coded_latency_ms": shared::summary(&mut all.lat), "screen_to_decoded_ms": shared::summary(&mut all.flash)});
    println!("SUMMARY {v}"); save(a, "summary", &v); Ok(())
}
async fn ws(State(a): State<A>, u: WebSocketUpgrade) -> Response { u.on_upgrade(move |s| async move {
    static N: AtomicU64 = AtomicU64::new(0); let me = N.fetch_add(1, Ordering::Relaxed); let (mut tx, mut rx) = s.split(); let mut sub = a.relay.subscribe();
    loop { tokio::select! {
        m = rx.next() => match m { Some(Ok(Message::Text(t))) => { let _ = a.relay.send((me, t.to_string())); } Some(Ok(_)) => {} _ => break },
        m = sub.recv() => match m { Ok((f, t)) if f != me => { if tx.send(Message::Text(t.into())).await.is_err() { break } } Ok(_) => {} Err(_) => break },
    } } }) }
/// Encoded frames over TCP: 8-byte capture time (phone clock, ms) + 1 byte keyframe flag + Annex B data.
async fn ingest(State(a): State<A>, Query(q): Query<std::collections::HashMap<String, String>>, u: WebSocketUpgrade) -> Response { u.max_message_size(16 << 20).max_frame_size(16 << 20).on_upgrade(move |mut s| async move {
    let (tx, rx) = mpsc::channel::<(f64, Bytes)>();
    let h = std::thread::spawn(move || { let (mut off, mut n, mut bytes, mut dec) = (vec![], 0u32, 0usize, None::<decode::Decoder>); let mut t0 = None::<Instant>; let mut size = (0, 0); let mut derr = 0;
        for (now, b) in rx { if b.len() < 10 { continue; } let cap = f64::from_be_bytes(b[..8].try_into().unwrap()); t0.get_or_insert(Instant::now()); n += 1; bytes += b.len(); off.push(now - cap);
            if dec.is_none() { dec = decode::Decoder::new(false).ok(); } if let Some(d) = dec.as_mut() { if d.feed(&b[9..], |_| {}).is_err() { derr += 1; } size = d.size; } }
        // Clocks differ, so report delay relative to the fastest frame.
        let min = off.iter().cloned().fold(f64::MAX, f64::min); let mut v: Vec<f64> = off.iter().map(|x| x - min).collect(); let secs = t0.map_or(1.0, |t| t.elapsed().as_secs_f64());
        json!({"kind": "tcp-rx", "frames": n, "fps": n as f64 / secs, "mbps": bytes as f64 * 8.0 / secs / 1e6, "size": format!("{}x{}", size.0, size.1), "decode_errors": derr, "extra_delay_ms": shared::summary(&mut v)}) });
    while let Some(Ok(m)) = s.recv().await { if let Message::Binary(b) = m { let _ = tx.send((SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64() * 1e3, b)); } }
    drop(tx); if let Ok(mut v) = tokio::task::spawn_blocking(move || h.join().unwrap()).await { v["label"] = json!(q.get("label")); println!("TCP {v}"); save(&a, "report", &v); }
}) }
fn lan_ip() -> Result<Ipv4Addr> { let s = UdpSocket::bind("0.0.0.0:0")?; s.connect("192.0.2.1:9")?; match s.local_addr()?.ip() { IpAddr::V4(v) => Ok(v), _ => anyhow::bail!("no IPv4") } }

#[tokio::main]
async fn main() -> Result<()> {
    unsafe { windows::Win32::Media::MediaFoundation::MFStartup(windows::Win32::Media::MediaFoundation::MF_VERSION, windows::Win32::Media::MediaFoundation::MFSTARTUP_FULL)?; windows::Win32::Media::timeBeginPeriod(1); }
    str0m::crypto::from_feature_flags().install_process_default(); let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let tf = certs::home().join("token"); if !tf.exists() { let mut b = [0u8; 9]; aws_lc_rs::rand::fill(&mut b).unwrap(); std::fs::write(&tf, b.iter().map(|x| format!("{x:02x}")).collect::<String>())?; }
    let token = std::fs::read_to_string(&tf)?; let lan = lan_ip()?;
    let l = certs::local(&[lan.into(), Ipv4Addr::LOCALHOST.into()].iter().filter(|i: &&IpAddr| !i.is_loopback()).cloned().collect::<Vec<_>>())?;
    let ts = certs::tailscale().map_err(|e| println!("Tailscale: {e}")).ok();
    let mut ips = vec![lan]; if let Some(t) = &ts { ips.push(t.1); }
    let app = Arc::new(App { token: token.clone(), ips: ips.clone(), flips: Default::default(), relay: tokio::sync::broadcast::channel(64).0, ca: l.ca_der.clone(), out: std::env::current_dir()?.join("results"), run: AtomicU64::new(1), nflips: AtomicU64::new(0) });
    const HTML: [(header::HeaderName, &str); 2] = [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-store")];
    let page = |f: &'static str| get(move || async move { (HTML, std::fs::read_to_string(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/web")).join(f)).unwrap_or_default()) });
    let r = Router::new().route("/", page("phone.html")).route("/send", page("send.html")).route("/rx", page("rx.html")).route("/flash", page("flash.html")).route("/offer", post(offer)).route("/ws", get(ws)).route("/ingest", get(ingest)).route("/sink", post(|b: Bytes| async move { b.len().to_string() }))
        .route("/report", post(|State(a): State<A>, Json(v): Json<Value>| async move { println!("REPORT {} ({} bytes)", v["kind"], v.to_string().len()); save(&a, "report", &v); }))
        .route("/flip", post(|State(a): State<A>, Json(v): Json<Value>| async move { a.nflips.fetch_add(1, Ordering::Relaxed); let mut f = a.flips.lock().unwrap(); f.push_back((v["t"].as_u64().unwrap_or(0) as u32, v["white"].as_bool().unwrap_or(false))); while f.len() > 20 { f.pop_front(); } }))
        .layer(middleware::from_fn_with_state(app.clone(), guard)).layer(DefaultBodyLimit::max(4 << 20)).with_state(app.clone());
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).with_safe_default_protocol_versions()?.with_no_client_auth().with_cert_resolver(Arc::new(certs::Pick { local: l.key, ts: ts.as_ref().map(|t| (t.0.clone(), t.2.clone())) })); tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    let tls = axum_server::tls_rustls::RustlsConfig::from_config(Arc::new(tls));
    // Bind only the two private addresses, never 0.0.0.0.
    for ip in &ips { let (r, t, ip) = (r.clone(), tls.clone(), *ip); tokio::spawn(async move { if let Err(e) = axum_server::bind_rustls(SocketAddr::from((ip, 8443)), t).serve(r.into_make_service()).await { println!("listen {ip}: {e}"); } }); }
    // This PC's own pages use loopback, so they need neither Tailscale DNS nor a certificate.
    { let r = r.clone(); let l = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 8481)).await?; tokio::spawn(async move { let _ = axum::serve(l, r).await; }); }
    let ca = app.ca.clone(); let plain = Router::new().route("/iris-ca.cer", get(move || async move { ([(header::CONTENT_TYPE, "application/x-x509-ca-cert"), (header::CONTENT_DISPOSITION, "attachment; filename=\"iris-ca.cer\"")], ca) }));
    let lst = tokio::net::TcpListener::bind((lan, 8480)).await?;
    let urls = json!({"tailscale": ts.as_ref().map(|t| format!("https://{}:8443/?k={token}", t.0)), "local": format!("https://{lan}:8443/?k={token}"), "certificate": format!("http://{lan}:8480/iris-ca.cer"), "ca_sha256": l.fingerprint, "base": format!("https://{}:8443", lan), "k": token});
    std::fs::write(certs::home().join("urls.json"), serde_json::to_string_pretty(&urls)?)?; for n in ["tailscale", "local", "certificate"] { if let Some(u) = urls[n].as_str() { let q = qrcode::QrCode::new(u)?; let (w, c) = (q.width(), q.to_colors()); let (z, m) = (8, 4); let t = (w + 2 * m) * z; let mut o = format!("P5 {t} {t} 255\n").into_bytes();
        for y in 0..t { for x in 0..t { let (i, j) = ((x / z).wrapping_sub(m), (y / z).wrapping_sub(m)); o.push(if i < w && j < w && c[j * w + i] == qrcode::Color::Dark { 0 } else { 255 }); } } std::fs::write(certs::home().join(format!("qr-{n}.pgm")), o)?; } }
    println!("ready; addresses saved to {}", certs::home().join("urls.json").display());
    axum::serve(lst, plain).await?; Ok(())
}
