//! The proxy against a tiny local "dev server": access cookie, picker injection, redirects, framing headers, websocket.

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Empty};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

async fn dev_server() -> u16 {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = Router::new()
        .route("/", get(|headers: HeaderMap| async move {
            let host = headers.get("host").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            let cookie = headers.get("cookie").and_then(|v| v.to_str().ok()).unwrap_or("-").to_string();
            ([("content-type", "text/html"), ("x-frame-options", "DENY")], format!("<html><body><p>host={host} cookie={cookie}</p></body></html>"))
        }))
        .route("/redir", get(move || async move { (StatusCode::FOUND, [("location", format!("http://localhost:{port}/next"))]).into_response() }))
        .route("/app.js", get(|| async { ([("content-type", "application/javascript")], "console.log('</body>')") }))
        .route("/ws", get(|ws: WebSocketUpgrade| async move {
            ws.on_upgrade(|mut s| async move {
                while let Some(Ok(m)) = s.recv().await {
                    if s.send(m).await.is_err() { break; }
                }
            })
        }));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

async fn get_raw(port: u16, path: &str, cookie: Option<&str>) -> (StatusCode, HeaderMap, String) {
    let io = TokioIo::new(TcpStream::connect(("127.0.0.1", port)).await.unwrap());
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io).await.unwrap();
    tokio::spawn(conn);
    let mut req = Request::builder().uri(path).header("host", format!("127.0.0.1:{port}"));
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    let resp: Response<hyper::body::Incoming> = sender.send_request(req.body(Empty::<Bytes>::new()).unwrap()).await.unwrap();
    let (parts, body) = resp.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (parts.status, parts.headers, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn refuses_the_daemon_itself() {
    assert!(super::open(4567, 4567).await.is_err());
}

#[tokio::test]
async fn proxies_a_dev_server_with_picker_and_websocket() {
    let dev = dev_server().await;
    let opened = super::open(dev, 1).await.unwrap();
    let (id, port, secret) = (opened["id"].as_str().unwrap().to_string(), opened["port"].as_u64().unwrap() as u16, opened["secret"].as_str().unwrap().to_string());
    assert_eq!(super::open(dev, 1).await.unwrap()["id"], id, "same dev server reuses the proxy");

    // No secret: refused. Wrong secret: refused. Right secret: cookie + redirect without the parameter.
    assert_eq!(get_raw(port, "/", None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(get_raw(port, "/?__drover_bp=nope", None).await.0, StatusCode::FORBIDDEN);
    let (status, headers, _) = get_raw(port, &format!("/?x=1&__drover_bp={secret}"), None).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/?x=1");
    let set_cookie = headers["set-cookie"].to_str().unwrap();
    assert!(set_cookie.contains("HttpOnly"));
    let cookie = format!("{}; app=1", set_cookie.split(';').next().unwrap());

    // HTML: picker injected, framing header gone, dev server sees localhost and only its own cookie.
    let (status, headers, body) = get_raw(port, "/", Some(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!headers.contains_key("x-frame-options"));
    assert!(body.contains(&format!("host=localhost:{dev} cookie=app=1")), "{body}");
    assert!(body.contains("<script data-drover-picker>") && body.ends_with("</body></html>"));

    // Other content is passed as is; self-redirects stay on the proxy.
    assert_eq!(get_raw(port, "/app.js", Some(&cookie)).await.2, "console.log('</body>')");
    assert_eq!(get_raw(port, "/redir", Some(&cookie)).await.1["location"], "/next");

    // Websocket (HMR) is piped both ways.
    let mut req = format!("ws://127.0.0.1:{port}/ws").into_client_request().unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (mut ws, _) = tokio_tungstenite::client_async(req, stream).await.unwrap();
    ws.send(Message::Text("ping".into())).await.unwrap();
    let echoed = ws.next().await.unwrap().unwrap();
    assert_eq!(echoed.into_text().unwrap().as_str(), "ping");

    assert!(super::close(&id));
    assert!(!super::close(&id));
}

#[tokio::test]
async fn nothing_listening_gives_a_readable_page() {
    let free = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap().local_addr().unwrap().port();
    let opened = super::open(free, 1).await.unwrap();
    let (port, secret) = (opened["port"].as_u64().unwrap() as u16, opened["secret"].as_str().unwrap().to_string());
    let cookie = format!("drover_bp_{port}={secret}");
    let (status, _, body) = get_raw(port, "/", Some(&cookie)).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(body.contains(&format!("Nothing answers on localhost:{free}")));
    super::close(opened["id"].as_str().unwrap());
}
