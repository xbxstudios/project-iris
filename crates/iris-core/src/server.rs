//! The HTTPS server the phone talks to. `guard` runs before every request, including unknown paths.
use crate::{
    certs::Certificates,
    net,
    pairing::{Access, Approval, Claim, Device},
    protocol::*,
    unix_now, APP_NAME,
};
use anyhow::{ensure, Context, Result};
use axum::{
    extract::{ws::*, DefaultBodyLimit, Extension, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use axum_server::{tls_rustls::RustlsConfig, Handle};
use base64::Engine;
use std::{
    collections::{HashMap, HashSet},
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

const DEVICE_COOKIE: &str = "__Host-iris";
const TICKET_COOKIE: &str = "__Host-iris-pair";
const YEAR_ISH: u64 = 34_560_000; // 400 days, the most browsers allow
const PING: Duration = Duration::from_secs(4);
const SILENCE: Duration = Duration::from_secs(13);

/// What the phone is given. Built into the program, so nothing is read from disk.
#[derive(Clone, Copy)]
pub struct Page {
    pub html: &'static str,
    /// Guides through trusting the certificate. Comes over plain HTTP, so it must not hold anything secret.
    pub setup: &'static str,
    pub worker: &'static str,
    pub icon: &'static [u8],
}

/// What the server tells the rest of the app.
#[derive(Debug)]
pub enum Event {
    /// A phone opened the certificate steps.
    SetupOpened,
    PairRequested(Approval),
    PairDone(Device),
    /// Dropping `out` closes the connection.
    Connected {
        conn: u64,
        device: Device,
        out: UnboundedSender<ServerMsg>,
    },
    Message {
        conn: u64,
        msg: ClientMsg,
    },
    Gone {
        conn: u64,
    },
}

struct Shared {
    access: Arc<Access>,
    events: UnboundedSender<Event>,
    /// `Host` values we answer to. Anything else is a rebinding attempt or a stale address.
    hosts: RwLock<HashSet<String>>,
    page: Page,
    /// The icon as text, so the page can carry it.
    icon: String,
    want: Mutex<CameraRequest>,
    next: std::sync::atomic::AtomicU64,
}
type S = Arc<Shared>;

pub struct Server {
    shared: S,
    app: Router,
    tls: RustlsConfig,
    open: Mutex<HashMap<SocketAddr, Handle<SocketAddr>>>,
    cert_page: Mutex<Option<(SocketAddr, tokio::task::JoinHandle<()>)>>,
    ca: Mutex<Vec<u8>>,
}

/// What a request has to prove. Every path is listed here or refused.
#[derive(Debug, PartialEq)]
enum Need<'a> {
    QrToken(&'a str),
    QrTokenHeader,
    Ticket,
    Device,
    DeviceOrInstall(&'a str),
    Install(&'a str),
    InstallHeader,
    Never,
}

fn need<'a>(m: &Method, path: &'a str) -> Need<'a> {
    match (m, path) {
        (&Method::GET, "/" | "/api/v1/session" | "/install" | "/worker.js") => Need::Device,
        (&Method::POST, "/api/v1/install") => Need::InstallHeader,
        (&Method::GET, "/api/v1/pair") => Need::Ticket,
        (&Method::POST, "/api/v1/pair") => Need::QrTokenHeader,
        (&Method::GET, p) => match (p.strip_prefix("/pair/"), p.strip_prefix("/home/")) {
            (Some(t), _) => Need::QrToken(t),
            // iOS may load the icon without cookies, so the link itself has to be enough.
            (_, Some(t)) => match t.strip_suffix("/icon.png") {
                Some(t) => Need::Install(t),
                None => Need::DeviceOrInstall(t),
            },
            _ => Need::Never,
        },
        _ => Need::Never,
    }
}

fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| p.trim().split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v))
}
fn set_cookie(name: &str, value: &str, secs: u64) -> (header::HeaderName, String) {
    (header::SET_COOKIE, format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={secs}"))
}

/// Requests from another website carry that site's origin. Native clients send none.
fn origin_ok(h: &HeaderMap, host: &str) -> bool {
    h.get(header::ORIGIN).is_none_or(|o| o.to_str().is_ok_and(|o| o.strip_prefix("https://") == Some(host)))
}

fn refuse() -> Response {
    let body = format!("<!doctype html><meta name=viewport content=\"width=device-width\"><meta name=color-scheme content=dark><title>{APP_NAME}</title><body style=\"font:17px/1.5 -apple-system,sans-serif;background:#000;color:#ededed;padding:15vh 24px;max-width:26em;margin:auto\"><h1 style=\"font-size:22px\">This phone isn't connected</h1><p style=\"color:#a0a0a0\">Scan the code shown in {APP_NAME} on your PC. Each code pairs one phone and works for five minutes.</p><p style=\"color:#a0a0a0\">Did it work a moment ago in a preview? Every browser on the phone connects on its own. Scan a new code, then open it in Safari or Chrome before you choose Allow.</p><p style=\"color:#a0a0a0\">Did you open this from the Home Screen? Remove that icon, scan the code with the Camera app, then use the Add to Home Screen button on the page.");
    (StatusCode::FORBIDDEN, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response()
}

async fn guard(State(s): State<S>, mut r: Request, next: Next) -> Response {
    let now = unix_now();
    let host = r.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default().to_ascii_lowercase();
    let known = s.hosts.read().unwrap().contains(&host);
    let allowed = known
        && origin_ok(r.headers(), &host)
        && match need(r.method(), r.uri().path()) {
            Need::QrToken(t) => s.access.token_ok(t, now),
            Need::QrTokenHeader => bearer(r.headers()).is_some_and(|t| s.access.token_ok(t, now)),
            Need::Ticket => cookie(r.headers(), TICKET_COOKIE).is_some_and(|t| s.access.ticket_ok(t, now)),
            Need::Device => match cookie(r.headers(), DEVICE_COOKIE).and_then(|c| s.access.device(c)) {
                Some(d) => {
                    r.extensions_mut().insert(d);
                    true
                }
                None => false,
            },
            Need::DeviceOrInstall(t) => remembered(&s, r.headers()) || s.access.install_ok(t, now),
            Need::Install(t) => s.access.install_ok(t, now),
            Need::InstallHeader => bearer(r.headers()).is_some_and(|t| s.access.install_ok(t, now)),
            Need::Never => false,
        };
    let mut res = if allowed { next.run(r).await } else { refuse() };
    let h = res.headers_mut();
    for (k, v) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'"));
    res
}
fn remembered(s: &S, h: &HeaderMap) -> bool {
    cookie(h, DEVICE_COOKIE).is_some_and(|c| s.access.device(c).is_some())
}
fn bearer(h: &HeaderMap) -> Option<&str> {
    h.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Pair ")
}

fn nonce() -> String {
    let mut b = [0u8; 16];
    let _ = aws_lc_rs::rand::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The whole phone page is one document, so nothing has to be served to phones that have not proven anything.
/// `home` tells the page how it was opened through an install link, `icon` where its Home Screen icon is.
/// The page also carries that icon, because iOS seems not to load it from a server with its own certificate.
fn page(s: &S, home: &str, icon: &str) -> Response {
    let nonce = nonce();
    let html = s
        .page
        .html
        .replace("{{NONCE}}", &nonce)
        .replace("{{HOME}}", home)
        .replace("{{ICON}}", icon)
        .replace("{{ICON_DATA}}", &s.icon)
        .replace("{{APP}}", APP_NAME);
    let csp = format!("default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; img-src 'self' data:; media-src blob: mediastream:; connect-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
            (header::CONTENT_SECURITY_POLICY, csp),
            (header::HeaderName::from_static("permissions-policy"), "camera=(self), microphone=()".into()),
        ],
        html,
    )
        .into_response()
}
/// `https` is where the page goes once the phone trusts the certificate, and the only place it may ask.
fn setup_page(html: &str, name: &str, https: &str) -> Response {
    let nonce = nonce();
    let html = html
        .replace("{{NONCE}}", &nonce)
        .replace("{{NAME}}", name)
        .replace("{{HTTPS}}", https)
        .replace("{{APP}}", APP_NAME);
    let csp = format!("default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; connect-src https://{https}; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, csp.as_str()),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        html,
    )
        .into_response()
}
async fn pair_page(State(s): State<S>) -> Response {
    page(&s, "", "data:,")
}
async fn home(State(s): State<S>, h: HeaderMap) -> Response {
    // Every visit pushes the cookie's expiry out again.
    let c = cookie(&h, DEVICE_COOKIE).unwrap_or_default();
    ([set_cookie(DEVICE_COOKIE, c, YEAR_ISH)], page(&s, "", "data:,")).into_response()
}

/// Sends a remembered phone to a link that its Home Screen app can start from.
async fn install(State(s): State<S>, Extension(d): Extension<Device>) -> Response {
    let t = s.access.issue_install(&d.id, unix_now());
    (StatusCode::SEE_OTHER, [(header::LOCATION, format!("/home/{t}"))]).into_response()
}
/// The Home Screen icon keeps this address for good. Its first visit has no cookie yet and claims one; later visits have it.
async fn installed(State(s): State<S>, Path(t): Path<String>, h: HeaderMap) -> Response {
    // The token ends up in the page, and a remembered phone could be sent here with anything in its place.
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return refuse();
    }
    let icon = format!("/home/{t}/icon.png");
    match cookie(&h, DEVICE_COOKIE).filter(|_| remembered(&s, &h)) {
        Some(c) => ([set_cookie(DEVICE_COOKIE, c, YEAR_ISH)], page(&s, "known", &icon)).into_response(),
        None => page(&s, "claim", &icon),
    }
}
async fn install_claim(State(s): State<S>, h: HeaderMap) -> Response {
    match bearer(&h).map(|t| s.access.redeem_install(t, unix_now())) {
        Some(Ok(Some(c))) => ([set_cookie(DEVICE_COOKIE, &c, YEAR_ISH)], StatusCode::NO_CONTENT).into_response(),
        Some(Err(_)) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        _ => refuse(),
    }
}
async fn icon(State(s): State<S>) -> Response {
    ([(header::CONTENT_TYPE, "image/png")], s.page.icon).into_response()
}
/// Only shows a message when the PC cannot be reached. It stores nothing from the page.
async fn worker(State(s): State<S>) -> Response {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], s.page.worker.replace("{{APP}}", APP_NAME))
        .into_response()
}

#[derive(serde::Deserialize)]
struct PairBody {
    protocol: u32,
    #[serde(default)]
    name: String,
}

async fn pair_start(State(s): State<S>, h: HeaderMap, Json(b): Json<PairBody>) -> Response {
    if b.protocol != VERSION {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"code": ErrorCode::UnsupportedProtocol})))
            .into_response();
    }
    let Some(t) = bearer(&h).and_then(|t| s.access.redeem(t, &b.name, unix_now())) else { return refuse() };
    let _ = s.events.send(Event::PairRequested(t.approval));
    (
        [set_cookie(TICKET_COOKIE, &t.secret, crate::pairing::APPROVAL_SECS)],
        Json(serde_json::json!({"digits": t.digits})),
    )
        .into_response()
}

/// Waits up to 20 seconds for the user's decision, then lets the phone ask again.
async fn pair_wait(State(s): State<S>, h: HeaderMap) -> Response {
    let ticket = cookie(&h, TICKET_COOKIE).unwrap_or_default();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match s.access.claim(ticket, cookie(&h, DEVICE_COOKIE), unix_now()) {
            Ok(Claim::Waiting) if Instant::now() < end => tokio::time::sleep(Duration::from_millis(200)).await,
            Ok(Claim::Waiting) => {
                return (StatusCode::ACCEPTED, Json(serde_json::json!({"state": "waiting"}))).into_response()
            }
            Ok(Claim::Approved { credential, device }) => {
                let _ = s.events.send(Event::PairDone(device));
                let mut r = Json(serde_json::json!({"state": "approved"})).into_response();
                for c in [set_cookie(DEVICE_COOKIE, &credential, YEAR_ISH), set_cookie(TICKET_COOKIE, "", 0)] {
                    r.headers_mut().append(c.0, c.1.parse().unwrap());
                }
                return r;
            }
            Ok(Claim::Refused) => {
                return (StatusCode::FORBIDDEN, Json(serde_json::json!({"state": "refused"}))).into_response()
            }
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    }
}

async fn session(State(s): State<S>, Extension(d): Extension<Device>, u: WebSocketUpgrade) -> Response {
    // Subscribe before upgrading, so a revoke during the handshake is not missed.
    let gone = s.access.on_revoke();
    u.max_message_size(256 << 10).max_frame_size(256 << 10).on_upgrade(move |mut w| async move {
        socket(s, d, &mut w, gone).await;
        // Dropping a connection with unread data resets it, and the phone would lose the last message, which says why.
        let _ = w.send(Message::Close(None)).await;
        let _ = tokio::time::timeout(Duration::from_secs(1), async { while let Some(Ok(_)) = w.recv().await {} }).await;
    })
}
async fn send(w: &mut WebSocket, m: &ServerMsg) -> bool {
    w.send(Message::Text(serde_json::to_string(m).unwrap().into())).await.is_ok()
}
async fn socket(s: S, d: Device, w: &mut WebSocket, mut revoked: tokio::sync::broadcast::Receiver<String>) {
    // Nothing counts as connected until a compatible client says hello.
    let hello = tokio::time::timeout(Duration::from_secs(5), w.recv()).await;
    match hello {
        Ok(Some(Ok(Message::Text(t)))) => match serde_json::from_str::<ClientMsg>(&t) {
            Ok(ClientMsg::Hello { protocol: VERSION, .. }) => {}
            Ok(ClientMsg::Hello { protocol, .. }) => {
                send(
                    w,
                    &ServerMsg::Error {
                        code: ErrorCode::UnsupportedProtocol,
                        message: format!("This PC speaks version {VERSION}, the phone speaks {protocol}."),
                    },
                )
                .await;
                return;
            }
            _ => {
                send(w, &ServerMsg::Error { code: ErrorCode::BadMessage, message: "Say hello first.".into() }).await;
                return;
            }
        },
        _ => return,
    }
    if s.access.devices().iter().all(|x| x.id != d.id) {
        send(w, &ServerMsg::Bye { reason: ByeReason::Revoked }).await;
        return;
    }
    let _ = s.access.seen(&d.id, unix_now());
    let want = s.want.lock().unwrap().clone();
    if !send(w, &ServerMsg::Welcome { protocol: VERSION, app: APP_NAME.into(), want }).await {
        return;
    }
    let conn = s.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out, mut rx): (_, UnboundedReceiver<ServerMsg>) = tokio::sync::mpsc::unbounded_channel();
    let id = d.id.clone();
    let _ = s.events.send(Event::Connected { conn, device: d, out });
    let (mut ping, mut heard) = (tokio::time::interval(PING), Instant::now());
    loop {
        tokio::select! {
            m = w.recv() => { heard = Instant::now(); match m {
                Some(Ok(Message::Text(t))) => match serde_json::from_str(&t) {
                    Ok(ClientMsg::Unknown) => {}
                    Ok(msg) => { let _ = s.events.send(Event::Message { conn, msg }); }
                    Err(e) => { if !send(w, &ServerMsg::Error { code: ErrorCode::BadMessage, message: e.to_string() }).await { break } }
                },
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            } }
            m = rx.recv() => match m { Some(m) => { if !send(w, &m).await || matches!(m, ServerMsg::Bye { .. }) { break } } None => break },
            r = revoked.recv() => if !matches!(r, Ok(x) if x != id) { send(w, &ServerMsg::Bye { reason: ByeReason::Revoked }).await; break },
            _ = ping.tick() => if heard.elapsed() > SILENCE || w.send(Message::Ping(Default::default())).await.is_err() { break },
        }
    }
    let _ = s.events.send(Event::Gone { conn });
}

impl Server {
    pub fn new(
        access: Arc<Access>,
        certs: Arc<Certificates>,
        ca: Vec<u8>,
        page: Page,
        events: UnboundedSender<Event>,
    ) -> Result<Self> {
        let shared = Arc::new(Shared {
            access,
            events,
            hosts: Default::default(),
            icon: base64::engine::general_purpose::STANDARD.encode(page.icon),
            page,
            want: Default::default(),
            next: 1.into(),
        });
        let app = Router::new()
            .route("/", get(home))
            .route("/pair/{token}", get(pair_page))
            .route("/api/v1/pair", get(pair_wait).post(pair_start))
            .route("/api/v1/session", get(session))
            .route("/install", get(install))
            .route("/home/{token}", get(installed))
            .route("/home/{token}/icon.png", get(icon))
            .route("/worker.js", get(worker))
            .route("/api/v1/install", post(install_claim))
            .layer(DefaultBodyLimit::max(16 << 10))
            .fallback(|| async { refuse() })
            .layer(middleware::from_fn_with_state(shared.clone(), guard))
            .with_state(shared.clone());
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut tls = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_cert_resolver(certs);
        tls.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            shared,
            app,
            tls: RustlsConfig::from_config(Arc::new(tls)),
            open: Default::default(),
            cert_page: Default::default(),
            ca: ca.into(),
        })
    }

    /// The settings a phone is asked for when it connects.
    pub fn set_want(&self, w: CameraRequest) {
        *self.shared.want.lock().unwrap() = w
    }

    /// The authority's public certificate, for the phones that open the next certificate page.
    pub fn set_ca(&self, der: Vec<u8>) {
        *self.ca.lock().unwrap() = der
    }

    /// Listens on exactly these addresses and stops listening everywhere else. Call inside a tokio runtime.
    pub fn listen(&self, addrs: &[SocketAddr], names: &[String]) -> Result<Vec<SocketAddr>> {
        for a in addrs {
            ensure!(net::may_listen(a.ip()), "{} is not a private address", a.ip())
        }
        let mut open = self.open.lock().unwrap();
        open.retain(|a, h| {
            let keep = addrs.contains(a);
            if !keep {
                h.shutdown()
            }
            keep
        });
        for a in addrs {
            if open.contains_key(a) {
                continue;
            }
            let l =
                TcpListener::bind(a).with_context(|| format!("port {} on {} is not available", a.port(), a.ip()))?;
            let (h, at) = (Handle::new(), l.local_addr()?);
            let srv = axum_server::from_tcp_rustls(l, self.tls.clone())?.handle(h.clone());
            let app = self.app.clone();
            tokio::spawn(async move {
                if let Err(e) = srv.serve(app.into_make_service()).await {
                    log::error!("the phone connection ended: {e}");
                }
            });
            open.insert(at, h);
        }
        let at: Vec<_> = open.keys().copied().collect();
        let mut hosts: HashSet<String> = at.iter().map(|a| a.to_string()).collect();
        for n in names {
            for a in &at {
                hosts.insert(format!("{}:{}", n.to_ascii_lowercase(), a.port()));
            }
        }
        *self.shared.hosts.write().unwrap() = hosts;
        Ok(at)
    }

    /// Plain HTTP for one thing: the public CA certificate, which the phone needs before it can trust HTTPS.
    /// `/ca/…` is the file, `/start/…` a page that explains it and goes on to `https` once the phone trusts it. The code
    /// for that is behind the `#` of the address, which browsers never send.
    pub fn offer_certificate(
        &self,
        addr: Option<SocketAddr>,
        name: &str,
        https: Option<SocketAddr>,
    ) -> Result<Option<SocketAddr>> {
        let mut cur = self.cert_page.lock().unwrap();
        if let (Some(a), Some((b, _))) = (addr, cur.as_ref()) {
            if a == *b {
                return Ok(addr);
            }
        }
        if let Some((_, t)) = cur.take() {
            t.abort()
        }
        let Some(a) = addr else { return Ok(None) };
        ensure!(net::may_listen(a.ip()), "{} is not a private address", a.ip());
        let l = TcpListener::bind(a).with_context(|| format!("port {} is not available", a.port()))?;
        l.set_nonblocking(true)?;
        let at = l.local_addr()?;
        let (s, ca, name) = (self.shared.clone(), self.ca.lock().unwrap().clone(), name.to_string());
        let https = https.map(|a| a.to_string()).unwrap_or_default();
        let app = Router::new().fallback(move |m: Method, u: Uri| {
            let ok = |start: &str| {
                let token = u.path().strip_prefix(start).filter(|_| m == Method::GET);
                token.is_some_and(|t| s.access.setup_token_ok(t, unix_now()))
            };
            let page = ok("/start/").then(|| setup_page(s.page.setup, &name, &https));
            let ca = ok("/ca/").then(|| ca.clone());
            if page.is_some() || ca.is_some() {
                let _ = s.events.send(Event::SetupOpened);
            }
            async move {
                if let Some(p) = page {
                    return p;
                }
                let Some(ca) = ca else { return refuse() };
                (
                    [
                        (header::CONTENT_TYPE, "application/x-x509-ca-cert"),
                        (header::CONTENT_DISPOSITION, "attachment; filename=\"local-ca.cer\""),
                        (header::CACHE_CONTROL, "no-store"),
                    ],
                    ca,
                )
                    .into_response()
            }
        });
        let l = tokio::net::TcpListener::from_std(l)?;
        *cur = Some((
            at,
            tokio::spawn(async move {
                if let Err(e) = axum::serve(l, app).await {
                    log::error!("the certificate page ended: {e}");
                }
            }),
        ));
        Ok(Some(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unlisted_paths_need_something_nobody_has() {
        for (m, p) in [
            (Method::GET, "/favicon.ico"),
            (Method::GET, "/api/v1/pair/"),
            (Method::GET, "/api/v2/session"),
            (Method::POST, "/"),
            (Method::PUT, "/api/v1/pair"),
            (Method::GET, "/pairs/x"),
            (Method::OPTIONS, "/"),
            (Method::GET, "/apple-touch-icon.png"),
            (Method::GET, "/manifest.json"),
            (Method::GET, "/api/v1/install"),
            (Method::POST, "/install"),
        ] {
            assert_eq!(need(&m, p), Need::Never, "{m} {p}");
        }
        assert_eq!(need(&Method::GET, "/pair/abc"), Need::QrToken("abc"));
        assert_eq!(need(&Method::GET, "/home/abc"), Need::DeviceOrInstall("abc"));
        assert_eq!(need(&Method::GET, "/home/abc/icon.png"), Need::Install("abc"));
    }
}
