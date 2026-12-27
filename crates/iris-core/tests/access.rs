//! Drives the real HTTPS server the way a phone, a stranger and a revoked phone would.
use futures_util::{SinkExt, StreamExt};
use iris_core::{certs::*, pairing::*, protocol::*, server::*, unix_now};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::mpsc::UnboundedReceiver,
};
use tokio_rustls::{client::TlsStream, TlsConnector};
use tokio_tungstenite::{
    tungstenite::{self, client::IntoClientRequest, Message},
    WebSocketStream,
};

struct T {
    at: SocketAddr,
    access: Arc<Access>,
    ev: UnboundedReceiver<Event>,
    srv: Server,
    tls: TlsConnector,
    dir: std::path::PathBuf,
}
impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn setup(name: &str) -> T {
    let dir = std::env::temp_dir().join(format!("iris-e2e-{name}-{}", std::process::id()));
    let ca = LocalCa::open(&dir).unwrap();
    let certs = Arc::new(Certificates::default());
    certs.set_local(ca.issue(&["127.0.0.1".parse().unwrap()]).unwrap());
    let access = Arc::new(Access::open(None).unwrap());
    let (tx, ev) = tokio::sync::mpsc::unbounded_channel();
    let srv = Server::new(
        access.clone(),
        certs,
        ca.der.clone(),
        Page {
            html: "<p>{{APP}} {{NONCE}} home={{HOME}} icon={{ICON}} data={{ICON_DATA}}</p>",
            setup: "<p>{{APP}} {{NONCE}} {{NAME}} to={{HTTPS}}</p>",
            worker: "// {{APP}}",
            icon: b"png",
        },
        tx,
    )
    .unwrap();
    let at = srv.listen(&["127.0.0.1:0".parse().unwrap()], &[]).unwrap()[0];
    // Only this install's authority is trusted, so a passing test also proves the certificate chain and its limits.
    let mut roots = rustls::RootCertStore::empty();
    roots.add(ca.der.clone().into()).unwrap();
    let conf = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    T { at, access, ev, srv, tls: TlsConnector::from(Arc::new(conf)), dir }
}

impl T {
    async fn stream(&self) -> TlsStream<TcpStream> {
        self.tls.connect("127.0.0.1".try_into().unwrap(), TcpStream::connect(self.at).await.unwrap()).await.unwrap()
    }
    async fn http(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
        let mut s = self.stream().await;
        let host = headers.iter().find(|h| h.0 == "Host").map_or(self.at.to_string(), |h| h.1.into());
        let mut q = format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for (k, v) in headers.iter().filter(|h| h.0 != "Host") {
            q += &format!("{k}: {v}\r\n");
        }
        s.write_all(format!("{q}\r\n{body}").as_bytes()).await.unwrap();
        let mut r = String::new();
        let _ = s.read_to_string(&mut r).await;
        (r.split(' ').nth(1).unwrap().parse().unwrap(), r)
    }
    async fn ws(&self, headers: &[(&str, &str)]) -> Result<WebSocketStream<TlsStream<TcpStream>>, u16> {
        let mut r = format!("wss://{}/api/v1/session", self.at).into_client_request().unwrap();
        for (k, v) in headers {
            r.headers_mut().insert(tungstenite::http::HeaderName::try_from(*k).unwrap(), v.parse().unwrap());
        }
        match tokio_tungstenite::client_async(r, self.stream().await).await {
            Ok((w, _)) => Ok(w),
            Err(tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
            Err(e) => panic!("{e}"),
        }
    }
    /// Pairs over HTTP and returns the Cookie header of the remembered phone.
    async fn pair(&mut self) -> String {
        let (tok, _) = self.access.issue_token(unix_now());
        let auth = format!("Pair {tok}");
        let (c, r) = self
            .http(
                "POST",
                "/api/v1/pair",
                &[("Authorization", &auth), ("Content-Type", "application/json")],
                r#"{"protocol":1,"name":"Test phone"}"#,
            )
            .await;
        assert_eq!(c, 200, "{r}");
        let ticket = get_cookie(&r, "__Host-iris-pair");
        let Some(Event::PairRequested(a)) = self.ev.recv().await else { panic!() };
        assert!(r.contains(&a.digits) && a.name == "Test phone");
        assert_eq!(self.http("GET", "/", &[("Cookie", &ticket)], "").await.0, 403, "a waiting phone has no access yet");
        assert!(self.access.decide(&a.id, true, unix_now()));
        let (c, r) = self.http("GET", "/api/v1/pair", &[("Cookie", &ticket)], "").await;
        assert_eq!(c, 200);
        assert!(r.contains("HttpOnly") && r.contains("Secure"));
        assert_eq!(
            self.http("GET", "/api/v1/pair", &[("Cookie", &ticket)], "").await.0,
            403,
            "the credential is given once"
        );
        assert!(matches!(self.ev.recv().await, Some(Event::PairDone(_))));
        get_cookie(&r, "__Host-iris")
    }
}
fn get_cookie(r: &str, name: &str) -> String {
    let line = r
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:") && l.contains(&format!("{name}=")))
        .unwrap_or_else(|| panic!("no {name} in {r}"));
    line.split_once(':').unwrap().1.split(';').next().unwrap().trim().into()
}
async fn next(w: &mut WebSocketStream<TlsStream<TcpStream>>) -> Option<ServerMsg> {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), w.next()).await.expect("no answer") {
            Some(Ok(Message::Text(t))) => return Some(serde_json::from_str(&t).unwrap()),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            _ => return None,
        }
    }
}
const HELLO: &str = r#"{"t":"hello","protocol":1,"client":{"kind":"test","version":"1"}}"#;

#[tokio::test]
async fn strangers_get_nothing_anywhere() {
    let t = setup("stranger").await;
    let fake = format!("__Host-iris=0123456789abcdef.{}", "0".repeat(64));
    for (m, p) in [
        ("GET", "/"),
        ("GET", "/pair/"),
        ("GET", "/pair/00000000000000000000000000000000"),
        ("POST", "/api/v1/pair"),
        ("GET", "/api/v1/pair"),
        ("GET", "/api/v1/session"),
        ("GET", "/anything"),
        ("DELETE", "/"),
        ("GET", "//"),
        ("GET", "/pair/../"),
        ("GET", "/ca/x"),
        ("GET", "/install"),
        ("GET", "/worker.js"),
        ("GET", "/home/"),
        ("GET", "/home/0000"),
        ("GET", "/home/0000/icon.png"),
        ("POST", "/api/v1/install"),
    ] {
        for h in [vec![], vec![("Cookie", fake.as_str())], vec![("Authorization", "Pair ")]] {
            let (c, r) = t.http(m, p, &h, "").await;
            assert_eq!(c, 403, "{m} {p}");
            assert!(r.contains("no-store") && r.contains("frame-ancestors 'none'"));
        }
    }
    assert_eq!(t.ws(&[]).await.err(), Some(403));
    assert_eq!(t.ws(&[("cookie", &fake)]).await.err(), Some(403));
}

#[tokio::test]
async fn pairing_then_session_then_revoke() {
    let mut t = setup("flow").await;
    let c = t.pair().await;
    let (code, r) = t.http("GET", "/", &[("Cookie", &c)], "").await;
    assert!(code == 200 && r.contains(iris_core::APP_NAME) && !r.contains("{{") && r.contains("script-src 'nonce-"));
    let mut w = t.ws(&[("cookie", &c)]).await.unwrap();
    w.send(Message::text(HELLO)).await.unwrap();
    assert!(matches!(next(&mut w).await, Some(ServerMsg::Welcome { protocol: 1, .. })));
    let Some(Event::Connected { conn, device, out }) = t.ev.recv().await else { panic!() };
    w.send(Message::text(r#"{"t":"camera","status":"live"}"#)).await.unwrap();
    assert!(matches!(t.ev.recv().await, Some(Event::Message { msg: ClientMsg::Camera(_), .. })));
    out.send(ServerMsg::Want(CameraRequest::for_mode(Mode::Studio))).unwrap();
    assert!(matches!(next(&mut w).await, Some(ServerMsg::Want(x)) if x.height == 2160));
    // Whatever the phone is saying meanwhile, it still hears why it was cut off.
    for _ in 0..200 {
        w.send(Message::text(r#"{"t":"camera","status":"live"}"#)).await.unwrap();
    }
    t.access.revoke(&device.id).unwrap();
    assert_eq!(next(&mut w).await, Some(ServerMsg::Bye { reason: ByeReason::Revoked }));
    assert_eq!(next(&mut w).await, None, "closed");
    loop {
        match t.ev.recv().await {
            Some(Event::Message { .. }) => {}
            Some(Event::Gone { conn: x }) if x == conn => break,
            _ => panic!(),
        }
    }
    assert_eq!(t.http("GET", "/", &[("Cookie", &c)], "").await.0, 403);
    assert_eq!(t.ws(&[("cookie", &c)]).await.err(), Some(403));
}

#[tokio::test]
async fn qr_link_can_move_to_another_browser_but_pairs_once() {
    let mut t = setup("once").await;
    let (tok, _) = t.access.issue_token(unix_now());
    let p = format!("/pair/{tok}");
    // Phones may fetch a scanned link more than once before the page runs.
    for _ in 0..2 {
        assert_eq!(t.http("GET", &p, &[], "").await.0, 200);
    }
    let auth = format!("Pair {tok}");
    let h = [("Authorization", auth.as_str()), ("Content-Type", "application/json")];
    assert_eq!(t.http("POST", "/api/v1/pair", &h, r#"{"protocol":99}"#).await.0, 400);
    // The iPhone's code scanner opens a preview, which asks. Then the user opens the same address in Safari.
    let mut asked = vec![];
    for _ in 0..2 {
        assert_eq!(t.http("GET", &p, &[], "").await.0, 200);
        let (c, r) = t.http("POST", "/api/v1/pair", &h, r#"{"protocol":1}"#).await;
        assert_eq!(c, 200);
        let Some(Event::PairRequested(a)) = t.ev.recv().await else { panic!() };
        asked.push((get_cookie(&r, "__Host-iris-pair"), a.id));
    }
    let [(preview, old), (safari, new)] = &asked[..] else { panic!() };
    assert!(!t.access.decide(old, true, unix_now()) && t.access.decide(new, true, unix_now()));
    assert_eq!(t.http("GET", "/api/v1/pair", &[("Cookie", preview)], "").await.0, 403);
    assert_eq!(t.http("GET", "/api/v1/pair", &[("Cookie", safari)], "").await.0, 200);
    assert_eq!(t.http("POST", "/api/v1/pair", &h, r#"{"protocol":1}"#).await.0, 403);
    assert_eq!(t.http("GET", &p, &[], "").await.0, 403);
    assert_eq!(t.access.devices().len(), 1);
}

#[tokio::test]
async fn home_screen_app_joins_the_same_phone_and_leaves_with_it() {
    let mut t = setup("home").await;
    let safari = t.pair().await;
    let (c, r) = t.http("GET", "/install", &[("Cookie", &safari)], "").await;
    assert_eq!(c, 303);
    let link: String = r.lines().find_map(|l| l.strip_prefix("location: ")).unwrap().trim().into();
    assert!(t.http("GET", &link, &[("Cookie", &safari)], "").await.1.contains("home=known"));
    let (_, r) = t.http("GET", "/", &[("Cookie", &safari)], "").await;
    assert!(r.contains("data=cG5n<"), "every page carries the icon");
    // The new app has no cookie yet. Looking at the link or its icon must not use it up.
    for _ in 0..2 {
        let (c, r) = t.http("GET", &link, &[], "").await;
        assert!(c == 200 && r.contains("home=claim") && !r.to_ascii_lowercase().contains("set-cookie"));
        assert_eq!(t.http("GET", &format!("{link}/icon.png"), &[], "").await.0, 200);
    }
    for p in ["/", "/worker.js", "/install", "/api/v1/session"] {
        assert_eq!(t.http("GET", p, &[], "").await.0, 403, "{p}");
    }
    let auth = format!("Pair {}", link.trim_start_matches("/home/"));
    assert_eq!(
        t.http("POST", "/api/v1/install", &[("Authorization", &auth), ("Origin", "https://evil.example")], "").await.0,
        403
    );
    let (c, r) = t.http("POST", "/api/v1/install", &[("Authorization", &auth)], "").await;
    assert_eq!(c, 204);
    let app = get_cookie(&r, "__Host-iris");
    assert_ne!(app, safari);
    assert_eq!(t.http("POST", "/api/v1/install", &[("Authorization", &auth)], "").await.0, 403, "single use");
    assert_eq!(t.http("GET", &link, &[], "").await.0, 403);
    assert_eq!(t.http("GET", &link, &[("Cookie", &app)], "").await.0, 200, "the icon keeps opening this address");
    assert_eq!(t.http("GET", "/home/%3Cb%3E", &[("Cookie", &app)], "").await.0, 403);
    assert_eq!(t.http("GET", "/worker.js", &[("Cookie", &app)], "").await.0, 200);
    for k in [&app, &safari] {
        t.ws(&[("cookie", k)]).await.unwrap();
    }
    let d = t.access.devices();
    assert_eq!(d.len(), 1);
    t.access.revoke(&d[0].id).unwrap();
    for k in [&app, &safari] {
        assert_eq!(t.http("GET", &link, &[("Cookie", k)], "").await.0, 403);
        assert_eq!(t.ws(&[("cookie", k)]).await.err(), Some(403));
    }
}

#[tokio::test]
async fn other_websites_and_host_names_are_refused() {
    let mut t = setup("origin").await;
    let c = t.pair().await;
    let own = format!("https://{}", t.at);
    assert_eq!(t.http("GET", "/", &[("Cookie", &c), ("Origin", &own)], "").await.0, 200);
    assert_eq!(t.http("GET", "/", &[("Cookie", &c), ("Origin", "https://evil.example")], "").await.0, 403);
    assert_eq!(t.http("GET", "/", &[("Cookie", &c), ("Host", "evil.example:8443")], "").await.0, 403);
    assert_eq!(t.ws(&[("cookie", &c), ("origin", "https://evil.example")]).await.err(), Some(403));
    assert_eq!(t.ws(&[("cookie", &c), ("origin", "null")]).await.err(), Some(403));
}

#[tokio::test]
async fn incompatible_or_rude_clients_are_told_and_closed() {
    let mut t = setup("proto").await;
    let c = t.pair().await;
    for (msg, want) in [
        (r#"{"t":"hello","protocol":2,"client":{}}"#, ErrorCode::UnsupportedProtocol),
        (r#"{"t":"offer","sdp":""}"#, ErrorCode::BadMessage),
    ] {
        let mut w = t.ws(&[("cookie", &c)]).await.unwrap();
        w.send(Message::text(msg)).await.unwrap();
        assert!(matches!(next(&mut w).await, Some(ServerMsg::Error { code, .. }) if code == want));
        assert_eq!(next(&mut w).await, None);
    }
    assert!(t.ev.try_recv().is_err(), "the app never hears about them");
}

#[tokio::test]
async fn certificate_download_needs_its_own_token_and_closes() {
    let mut t = setup("ca").await;
    let local = Some("127.0.0.1:0".parse().unwrap());
    let at = t.srv.offer_certificate(local, "Test CA", Some(t.at)).unwrap().unwrap();
    let get = |p: String| async move {
        let mut s = TcpStream::connect(at).await.unwrap();
        s.write_all(format!("GET {p} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        let mut v = vec![];
        s.read_to_end(&mut v).await.unwrap();
        String::from_utf8_lossy(&v).into_owned()
    };
    assert!(
        get("/ca/nope".into()).await.starts_with("HTTP/1.1 403") && get("/".into()).await.starts_with("HTTP/1.1 403")
    );
    let (qr, _) = t.access.issue_token(unix_now());
    for p in ["/ca/", "/start/"] {
        assert!(get(format!("{p}{qr}")).await.starts_with("HTTP/1.1 403"));
        assert!(get(p.into()).await.starts_with("HTTP/1.1 403"));
    }
    assert!(t.ev.try_recv().is_err(), "a stranger does not look like a phone that scanned");
    let setup = t.access.issue_setup_token(unix_now());
    let ok = get(format!("/ca/{setup}")).await;
    assert!(ok.starts_with("HTTP/1.1 200") && !ok.contains("PRIVATE"));
    assert!(matches!(t.ev.try_recv(), Ok(Event::SetupOpened)));
    let page = get(format!("/start/{setup}")).await;
    assert!(page.starts_with("HTTP/1.1 200") && !page.contains("{{"));
    assert!(
        page.contains(&format!("Test CA to={}</p>", t.at)) && page.contains(&format!("connect-src https://{};", t.at))
    );
    assert!(!page.contains(&qr), "the pairing code never travels over plain HTTP");
    t.srv.offer_certificate(None, "", None).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(TcpStream::connect(at).await.is_err());
}

#[tokio::test]
async fn public_addresses_cannot_be_opened() {
    let t = setup("bind").await;
    for a in ["0.0.0.0:0", "[::]:0", "8.8.8.8:0"] {
        assert!(t.srv.listen(&[a.parse().unwrap()], &[]).is_err());
        assert!(t.srv.offer_certificate(Some(a.parse().unwrap()), "", None).is_err());
    }
    assert_eq!(t.http("GET", "/", &[], "").await.0, 403, "still serving");
    t.srv.listen(&[], &[]).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(TcpStream::connect(t.at).await.is_err(), "an address that went away is closed");
}
