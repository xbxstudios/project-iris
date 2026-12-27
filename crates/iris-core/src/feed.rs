//! The OBS feed: a page without any interface that shows the finished picture, for a Browser Source on this PC.
//! Listens on loopback only. The address holds a secret, so other websites and programs that don't know it get nothing.
use crate::{
    pairing::{hash, same, secret, Hash},
    APP_NAME,
};
use anyhow::{Context, Result};
use axum::{
    body::Bytes,
    extract::{ws::*, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{
    broadcast::{self, error::RecvError},
    mpsc::UnboundedSender,
    watch,
};

/// Two seconds at 60 fps. A viewer further behind continues with the next full picture.
const BACKLOG: usize = 120;

/// What the feed asks of the rest of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedEvent {
    /// Somebody watches now, or nobody does anymore. Without viewers nothing has to be encoded.
    Watched(bool),
    /// A viewer needs a full picture to start from.
    Fresh,
}

#[derive(Clone)]
enum Item {
    Picture { key: bool, message: Bytes },
    Blank,
}

struct Shared {
    key: String,
    key_hash: Hash,
    page: &'static str,
    items: broadcast::Sender<Item>,
    closed: watch::Sender<()>,
    events: UnboundedSender<FeedEvent>,
    viewers: Mutex<usize>,
    host: Mutex<String>,
}
type S = Arc<Shared>;

/// Cheap to clone and safe to use from the encoder's thread.
#[derive(Clone)]
pub struct FeedInput(S);
impl FeedInput {
    /// One H.264 picture with start codes. Full pictures carry their parameter sets. `time` is in microseconds.
    pub fn picture(&self, key: bool, time: i64, h264: &[u8]) {
        let message = [&[key as u8][..], &time.to_le_bytes(), h264].concat().into();
        let _ = self.0.items.send(Item::Picture { key, message });
    }
    /// Shows nothing until the next picture, so the scene behind it is visible.
    pub fn blank(&self) {
        let _ = self.0.items.send(Item::Blank);
    }
}

pub struct Feed {
    shared: S,
    open: Option<(SocketAddr, tokio::task::JoinHandle<()>)>,
}

/// Part of the address for good, so OBS keeps working after a restart.
pub fn new_key() -> String {
    secret()
}

impl Feed {
    pub fn new(key: String, page: &'static str, events: UnboundedSender<FeedEvent>) -> Self {
        Self {
            shared: Arc::new(Shared {
                key_hash: hash(&key),
                key,
                page,
                items: broadcast::channel(BACKLOG).0,
                closed: watch::channel(()).0,
                events,
                viewers: Mutex::new(0),
                host: Default::default(),
            }),
            open: None,
        }
    }
    /// Closes the feed and gives it another address.
    pub fn renew(&mut self, key: String) {
        *self = Self::new(key, self.shared.page, self.shared.events.clone());
    }
    pub fn input(&self) -> FeedInput {
        FeedInput(self.shared.clone())
    }
    /// The address for the Browser Source, while the feed is on.
    pub fn url(&self) -> Option<String> {
        self.open.as_ref().map(|(at, _)| format!("http://{at}/{}", self.shared.key))
    }

    /// Call inside a tokio runtime. Does nothing if it is open already.
    pub fn open(&mut self, port: u16) -> Result<()> {
        if self.open.is_some() {
            return Ok(());
        }
        let l =
            TcpListener::bind((Ipv4Addr::LOCALHOST, port)).with_context(|| format!("port {port} is not available"))?;
        l.set_nonblocking(true)?;
        let at = l.local_addr()?;
        *self.shared.host.lock().unwrap() = at.to_string();
        let app = Router::new()
            .route("/{key}", get(page))
            .route("/{key}/live", get(live))
            .fallback(|| async { refuse() })
            .layer(middleware::from_fn_with_state(self.shared.clone(), guard))
            .with_state(self.shared.clone());
        let l = tokio::net::TcpListener::from_std(l)?;
        self.open = Some((
            at,
            tokio::spawn(async move {
                if let Err(e) = axum::serve(l, app).await {
                    log::error!("the OBS feed ended: {e}");
                }
            }),
        ));
        Ok(())
    }
    /// Also ends the viewers that are connected.
    pub fn close(&mut self) {
        if let Some((_, t)) = self.open.take() {
            t.abort();
            let _ = self.shared.closed.send(());
        }
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.close()
    }
}

fn refuse() -> Response {
    StatusCode::FORBIDDEN.into_response()
}

/// Another website could reach loopback through the user's browser. It would carry its own origin or host name.
fn allowed(s: &Shared, r: &Request) -> bool {
    let host = s.host.lock().unwrap().clone();
    let is = |name, want: &str| r.headers().get(name).is_some_and(|v| v.as_bytes() == want.as_bytes());
    let own = is(header::HOST, &host)
        && (!r.headers().contains_key(header::ORIGIN) || is(header::ORIGIN, &format!("http://{host}")));
    let path = r.uri().path().strip_prefix('/').unwrap_or_default();
    own && r.method() == Method::GET && same(&s.key_hash, path.strip_suffix("/live").unwrap_or(path))
}
/// Runs before every request, including unknown paths.
async fn guard(State(s): State<S>, r: Request, next: Next) -> Response {
    let ok = allowed(&s, &r);
    let mut res = if ok { next.run(r).await } else { refuse() };
    let h = res.headers_mut();
    for (k, v) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    res
}

async fn page(State(s): State<S>) -> Response {
    let nonce = secret();
    let csp = format!("default-src 'none'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()), (header::CONTENT_SECURITY_POLICY, csp)],
        s.page.replace("{{NONCE}}", &nonce).replace("{{APP}}", APP_NAME),
    )
        .into_response()
}

/// Counts one viewer for as long as it lives.
struct Viewer(S);
impl Viewer {
    fn new(s: S) -> Self {
        {
            let mut n = s.viewers.lock().unwrap();
            *n += 1;
            if *n == 1 {
                let _ = s.events.send(FeedEvent::Watched(true));
            }
        }
        Self(s)
    }
}
impl Drop for Viewer {
    fn drop(&mut self) {
        let mut n = self.0.viewers.lock().unwrap();
        *n -= 1;
        if *n == 0 {
            let _ = self.0.events.send(FeedEvent::Watched(false));
        }
    }
}

async fn live(State(s): State<S>, u: WebSocketUpgrade) -> Response {
    // Before upgrading, so switching the feed off during the handshake is not missed.
    let mut closed = s.closed.subscribe();
    u.max_message_size(1 << 10).on_upgrade(move |mut w| async move {
        let mut items = s.items.subscribe();
        let _viewer = Viewer::new(s.clone());
        let _ = s.events.send(FeedEvent::Fresh);
        let mut started = false;
        loop {
            let item = tokio::select! {
                i = items.recv() => i,
                // The page sends nothing, so this only notices that it is gone.
                m = w.recv() => match m { Some(Ok(_)) => continue, _ => break },
                _ = closed.changed() => break,
            };
            let message = match item {
                Ok(Item::Picture { key, message }) => {
                    started |= key;
                    if !started {
                        continue;
                    }
                    message
                }
                // The encoder may still deliver a picture from before. It would stay on screen, so the next one has to be full.
                Ok(Item::Blank) => {
                    started = false;
                    Bytes::new()
                }
                // Pictures build on each other, so after a gap only a full one makes sense.
                Err(RecvError::Lagged(_)) => {
                    started = false;
                    let _ = s.events.send(FeedEvent::Fresh);
                    continue;
                }
                Err(RecvError::Closed) => break,
            };
            // A viewer that stopped reading must not stay connected for good.
            if !matches!(
                tokio::time::timeout(Duration::from_secs(10), w.send(Message::Binary(message))).await,
                Ok(Ok(()))
            ) {
                break;
            }
        }
    })
}
