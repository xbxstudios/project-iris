//! The OBS feed as OBS, another website and a curious program would use it.
use futures_util::StreamExt;
use iris_core::feed::*;
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::mpsc::{unbounded_channel, UnboundedReceiver},
    time::timeout,
};
use tokio_tungstenite::{
    client_async,
    tungstenite::{self, client::IntoClientRequest, Message},
    WebSocketStream,
};

const PAGE: &str = "<p>{{APP}} {{NONCE}}</p>";
fn feed() -> (Feed, UnboundedReceiver<FeedEvent>, String, String) {
    let (tx, rx) = unbounded_channel();
    let mut f = Feed::new(new_key(), PAGE, tx);
    assert_eq!(f.url(), None, "off until asked");
    f.open(0).unwrap();
    let url = f.url().unwrap();
    let (host, path) =
        url.strip_prefix("http://").unwrap().split_once('/').map(|(h, p)| (h.to_string(), format!("/{p}"))).unwrap();
    assert!(host.starts_with("127.0.0.1:") && path.len() == 33, "{url}");
    (f, rx, host, path)
}
async fn http(at: &str, method: &str, path: &str, host: &str, more: &str) -> (u16, String) {
    let mut s = TcpStream::connect(at).await.unwrap();
    s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{more}\r\n").as_bytes())
        .await
        .unwrap();
    let mut r = String::new();
    let _ = s.read_to_string(&mut r).await;
    (r.split(' ').nth(1).unwrap().parse().unwrap(), r)
}
async fn watch(host: &str, path: &str, origin: Option<&str>) -> Result<WebSocketStream<TcpStream>, u16> {
    let mut r = format!("ws://{host}{path}/live").into_client_request().unwrap();
    if let Some(o) = origin {
        r.headers_mut().insert("Origin", o.parse().unwrap());
    }
    match client_async(r, TcpStream::connect(host).await.unwrap()).await {
        Ok((w, _)) => Ok(w),
        Err(tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}
async fn next(w: &mut WebSocketStream<TcpStream>) -> Option<Vec<u8>> {
    match timeout(Duration::from_secs(5), w.next()).await.expect("nothing arrived") {
        Some(Ok(Message::Binary(b))) => Some(b.to_vec()),
        _ => None,
    }
}
async fn event(rx: &mut UnboundedReceiver<FeedEvent>) -> FeedEvent {
    timeout(Duration::from_secs(5), rx.recv()).await.expect("no event").unwrap()
}

#[tokio::test]
async fn only_the_exact_address_opens_it() {
    let (_f, _rx, at, path) = feed();
    let (c, r) = http(&at, "GET", &path, &at, "").await;
    assert!(c == 200 && r.contains("frame-ancestors 'none'") && !r.contains("{{"), "{r}");
    let wrong = format!("/{}", new_key());
    for (m, p, h, more) in [
        ("GET", "/", &*at, ""),
        ("GET", &*wrong, &at, ""),
        ("GET", &path[..32], &at, ""),
        ("GET", &format!("{path}/"), &at, ""),
        ("GET", &format!("{path}/other"), &at, ""),
        ("GET", &format!("{path}/live/x"), &at, ""),
        ("GET", &format!("/{path}"), &at, ""),
        ("POST", &path, &at, ""),
        ("GET", &path, "evil.example", ""),
        ("GET", &path, "localhost", ""),
        ("GET", &path, &at, "Origin: https://evil.example\r\n"),
        ("GET", "/favicon.ico", &at, ""),
    ] {
        let (c, r) = http(&at, m, p, h, more).await;
        assert!(c == 403 && !r.contains(&path[1..]), "{m} {p} {h} {more}: {r}");
    }
    assert_eq!(watch(&at, &path, Some("https://evil.example")).await.err(), Some(403));
    assert_eq!(watch(&at, &path, Some("null")).await.err(), Some(403));
    assert_eq!(watch(&at, &wrong, None).await.err(), Some(403));
}

#[tokio::test]
async fn viewers_start_at_a_full_picture_and_are_counted() {
    let (mut f, mut rx, at, path) = feed();
    let (own, input) = (format!("http://{at}"), f.input());
    input.picture(true, 1, b"nobody watches");
    let mut a = watch(&at, &path, Some(&own)).await.unwrap();
    assert_eq!([event(&mut rx).await, event(&mut rx).await], [FeedEvent::Watched(true), FeedEvent::Fresh]);
    input.picture(false, 2, b"useless alone");
    input.picture(true, 0x0102, b"full");
    input.picture(false, 4, b"next");
    input.blank();
    assert_eq!(next(&mut a).await.unwrap(), [&[1, 2, 1, 0, 0, 0, 0, 0, 0][..], b"full"].concat());
    assert_eq!(next(&mut a).await.unwrap(), [&[0, 4, 0, 0, 0, 0, 0, 0, 0][..], b"next"].concat());
    assert_eq!(next(&mut a).await.unwrap(), b"");
    input.picture(false, 5, b"late, from before");
    input.picture(true, 6, b"back");
    assert_eq!(next(&mut a).await.unwrap()[9..], *b"back");
    let mut b = watch(&at, &path, None).await.unwrap();
    assert_eq!(event(&mut rx).await, FeedEvent::Fresh);
    drop(a);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(rx.try_recv().is_err(), "one is still watching");
    // Switching it off ends viewers at once, and nothing answers anymore.
    f.close();
    assert_eq!(next(&mut b).await, None);
    assert_eq!(event(&mut rx).await, FeedEvent::Watched(false));
    assert!(TcpStream::connect(&*at).await.is_err() && f.url().is_none());
    // The same address works again, so OBS finds it.
    f.open(at.rsplit_once(':').unwrap().1.parse().unwrap()).unwrap();
    assert_eq!(f.url(), Some(format!("http://{at}{path}")));
    assert_eq!(http(&at, "GET", &path, &at, "").await.0, 200);
}

#[tokio::test]
async fn a_slow_viewer_continues_with_a_full_picture() {
    let (f, mut rx, at, path) = feed();
    let input = f.input();
    let mut w = watch(&at, &path, None).await.unwrap();
    event(&mut rx).await;
    event(&mut rx).await;
    // Far more than the sockets and the backlog hold, while nobody reads.
    let big = vec![7u8; 1 << 20];
    input.picture(true, 0, &big);
    for i in 1..400 {
        input.picture(false, i, &big);
        if i % 20 == 0 {
            tokio::task::yield_now().await;
        }
    }
    let seen = async {
        loop {
            if rx.try_recv() == Ok(FeedEvent::Fresh) {
                input.picture(true, 1000, b"full");
            }
            let m = tokio::select! { m = next(&mut w) => m.unwrap(), _ = tokio::time::sleep(Duration::from_millis(20)) => continue };
            if m.len() == 13 {
                assert_eq!(m[0], 1);
                break;
            }
        }
    };
    timeout(Duration::from_secs(20), seen).await.expect("never recovered");
}
