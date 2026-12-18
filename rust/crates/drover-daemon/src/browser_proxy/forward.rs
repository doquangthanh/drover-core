//! One request through the browser proxy: access check, then HTTP (streamed; HTML gets the picker) or a websocket
//! upgrade piped both ways. A fresh loopback connection per request keeps it simple (dev servers are local).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;

use super::ProxyState;
use super::rewrite::{
    SECRET_PARAM, cookie_name, downstream_response_headers, has_secret_cookie, inject_picker, secret_param,
    strip_secret_param, upstream_request_headers, wants_injection,
};

/// HTML pages above this are passed through without the picker (dev pages are far smaller).
const MAX_HTML_BYTES: usize = 8 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub fn router(state: Arc<ProxyState>) -> Router {
    Router::new().fallback(handle).with_state(state)
}

async fn handle(State(st): State<Arc<ProxyState>>, req: Request) -> Response {
    let query = req.uri().query().unwrap_or("").to_string();
    if let Some(given) = secret_param(&query) {
        return if super::same_secret(given, &st.secret) { enter(&st, req.uri().path(), &query) } else { forbidden() };
    }
    if !has_secret_cookie(req.headers(), st.port, &st.secret) {
        return forbidden();
    }
    st.touch();
    let websocket = req.headers().get(header::UPGRADE).is_some();
    match forward(&st, req, websocket).await {
        Ok(resp) => resp,
        Err(e) => unreachable_page(st.target_port, &e),
    }
}

/// First load: set the access cookie, then the same URL without the secret.
fn enter(st: &ProxyState, path: &str, query: &str) -> Response {
    let location = match strip_secret_param(query) {
        Some(q) => format!("{path}?{q}"),
        None => path.to_string(),
    };
    let cookie = format!("{}={}; Path=/; HttpOnly; SameSite=Lax", cookie_name(st.port), st.secret);
    let mut resp = StatusCode::FOUND.into_response();
    let h = resp.headers_mut();
    if let (Ok(loc), Ok(c)) = (HeaderValue::from_str(&location), HeaderValue::from_str(&cookie)) {
        h.insert(header::LOCATION, loc);
        h.insert(header::SET_COOKIE, c);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

fn forbidden() -> Response {
    (StatusCode::FORBIDDEN, format!("Open this page from Drover's Browser view (missing or wrong {SECRET_PARAM}).\n")).into_response()
}

fn unreachable_page(port: u16, why: &str) -> Response {
    let html = format!(
        "<!doctype html><meta charset=utf-8><body style=\"font:14px system-ui;padding:24px;color:#888\">\
         <h3 style=\"color:inherit\">Nothing answers on localhost:{port}</h3><p>Start the dev server, then reload.</p>\
         <p style=\"font-size:12px\">{}</p></body>",
        why.replace('<', "&lt;"));
    (StatusCode::BAD_GATEWAY, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

/// Connect to the dev server on 127.0.0.1 or ::1 (whichever answered last first). Never DNS.
async fn connect(st: &ProxyState) -> Result<TcpStream, String> {
    let v6_first = st.v6.load(Ordering::Relaxed);
    let order: [(bool, &str); 2] = if v6_first { [(true, "::1"), (false, "127.0.0.1")] } else { [(false, "127.0.0.1"), (true, "::1")] };
    let mut last = String::new();
    for (v6, ip) in order {
        match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((ip, st.target_port))).await {
            Ok(Ok(s)) => {
                st.v6.store(v6, Ordering::Relaxed);
                return Ok(s);
            }
            Ok(Err(e)) => last = e.to_string(),
            Err(_) => last = "timed out".into(),
        }
    }
    Err(last)
}

async fn forward(st: &Arc<ProxyState>, mut req: Request, websocket: bool) -> Result<Response, String> {
    let path_q = req.uri().path_and_query().map(|p| p.as_str()).unwrap_or("/").to_string();
    let mut up = axum::http::Request::builder().method(req.method().clone()).uri(&path_q);
    *up.headers_mut().expect("fresh builder") = upstream_request_headers(req.headers(), st.target_port, st.port, websocket);
    let client_upgrade = websocket.then(|| hyper::upgrade::on(&mut req));
    let body = if websocket || req.method() == Method::GET || req.method() == Method::HEAD { Body::empty() } else { req.into_body() };
    let up = up.body(body).map_err(|e| e.to_string())?;

    let io = TokioIo::new(connect(st).await?);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io).await.map_err(|e| e.to_string())?;
    tokio::spawn(async move { let _ = conn.with_upgrades().await; });
    let mut resp = sender.send_request(up).await.map_err(|e| e.to_string())?;

    let switching = resp.status() == StatusCode::SWITCHING_PROTOCOLS;
    let headers = downstream_response_headers(resp.headers(), st.target_port, switching);
    if switching && let Some(client_upgrade) = client_upgrade {
        let server_upgrade = hyper::upgrade::on(&mut resp);
        let mut stop = st.stop.clone();
        tokio::spawn(async move {
            let (Ok(a), Ok(b)) = (client_upgrade.await, server_upgrade.await) else { return };
            let (mut a, mut b) = (TokioIo::new(a), TokioIo::new(b));
            tokio::select! {
                _ = tokio::io::copy_bidirectional(&mut a, &mut b) => {}
                _ = stop.wait_for(|s| *s) => {}
            }
        });
        let mut out = Response::new(Body::empty());
        *out.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
        *out.headers_mut() = headers;
        return Ok(out);
    }

    let status = resp.status();
    let inject = wants_injection(resp.headers()) && !switching;
    let body = resp.into_body();
    let mut out = if inject {
        let limited = http_body_util::Limited::new(body, MAX_HTML_BYTES);
        let bytes = limited.collect().await.map_err(|e| format!("page too large or cut off: {e}"))?.to_bytes();
        Response::new(Body::from(inject_picker(&bytes)))
    } else {
        Response::new(Body::new(body))
    };
    *out.status_mut() = status;
    *out.headers_mut() = headers;
    if inject {
        out.headers_mut().remove(header::CONTENT_LENGTH);
        out.headers_mut().remove(header::ETAG);
    }
    Ok(out)
}
