//! Pure rewrites of the browser proxy: request/response headers, the access cookie, and the picker injection.

use axum::http::{HeaderMap, HeaderName, HeaderValue, header};

use super::target::rewrite_location;

/// Query parameter that carries the proxy secret on the first load; it becomes a cookie and is removed from the URL.
pub const SECRET_PARAM: &str = "__drover_bp";

/// The design-mode picker, put into every HTML page the proxy serves (see `picker.js`).
/// The Design Mode picker (also given to the Electron window by `browser.picker`, which runs it without the proxy).
pub const PICKER_JS: &str = include_str!("picker.js");

/// Hop-by-hop headers (RFC 9110 7.6.1) plus the old proxy ones: never forwarded either way.
const HOP_BY_HOP: [&str; 8] =
    ["connection", "keep-alive", "proxy-connection", "proxy-authenticate", "proxy-authorization", "te", "trailer", "transfer-encoding"];

pub fn cookie_name(proxy_port: u16) -> String {
    format!("drover_bp_{proxy_port}")
}

/// Does the `Cookie` header carry this proxy's secret? (Cookies are per host, not per port: the name holds the port.)
pub fn has_secret_cookie(headers: &HeaderMap, proxy_port: u16, secret: &str) -> bool {
    let name = cookie_name(proxy_port);
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).any(|pair| {
        pair.trim().split_once('=').is_some_and(|(k, v)| k == name && super::same_secret(v, secret))
    })
}

/// `query` without the secret parameter (None when it was the only one).
pub fn strip_secret_param(query: &str) -> Option<String> {
    let kept: Vec<&str> = query.split('&').filter(|kv| !kv.is_empty() && kv.split('=').next() != Some(SECRET_PARAM)).collect();
    (!kept.is_empty()).then(|| kept.join("&"))
}

/// The secret parameter's value, if the query has it.
pub fn secret_param(query: &str) -> Option<&str> {
    query.split('&').find_map(|kv| kv.strip_prefix(SECRET_PARAM)?.strip_prefix('='))
}

/// Headers for the dev server. The dev server sees itself as `localhost:<port>` (Vite and Next check Host/Origin);
/// compression is turned off so HTML can be rewritten; Drover's own cookie never leaves the proxy.
pub fn upstream_request_headers(incoming: &HeaderMap, target_port: u16, proxy_port: u16, websocket: bool) -> HeaderMap {
    let mut out = HeaderMap::new();
    let ours = cookie_name(proxy_port);
    let base = format!("http://localhost:{target_port}");
    for (name, value) in incoming {
        let n = name.as_str();
        if (HOP_BY_HOP.contains(&n) && !(websocket && n == "connection")) || (!websocket && n == "upgrade") {
            continue;
        }
        match n {
            "host" | "accept-encoding" => {}
            "origin" => insert(&mut out, name, &base),
            "referer" => insert(&mut out, name, &swap_origin(value.to_str().unwrap_or(""), &base)),
            "cookie" => {
                let kept: Vec<&str> = value.to_str().unwrap_or("").split(';').map(str::trim)
                    .filter(|p| !p.is_empty() && p.split('=').next() != Some(ours.as_str())).collect();
                if !kept.is_empty() {
                    insert(&mut out, name, &kept.join("; "));
                }
            }
            _ => { out.append(name.clone(), value.clone()); }
        }
    }
    insert(&mut out, &header::HOST, &format!("localhost:{target_port}"));
    out
}

/// Headers back to the browser: hop-by-hop gone, framing blockers (X-Frame-Options, CSP) gone so the page shows in
/// Drover's frame and the picker may run, redirects to the dev server kept on the proxy.
pub fn downstream_response_headers(upstream: &HeaderMap, target_port: u16, switching: bool) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in upstream {
        let n = name.as_str();
        if (HOP_BY_HOP.contains(&n) && !(switching && n == "connection")) || (!switching && n == "upgrade") {
            continue;
        }
        match n {
            "x-frame-options" | "content-security-policy" | "content-security-policy-report-only" => {}
            "location" => insert(&mut out, name, &rewrite_location(value.to_str().unwrap_or(""), target_port)),
            _ => { out.append(name.clone(), value.clone()); }
        }
    }
    out
}

/// `http://<anything>/path` -> `<base>/path` (the Referer of the proxy page, seen from the dev server).
fn swap_origin(url: &str, base: &str) -> String {
    let Some((_, rest)) = url.split_once("://") else { return url.to_string() };
    match rest.find('/') {
        Some(i) => format!("{base}{}", &rest[i..]),
        None => base.to_string(),
    }
}

fn insert(map: &mut HeaderMap, name: &HeaderName, value: &str) {
    if let Ok(v) = HeaderValue::from_str(value) {
        map.insert(name.clone(), v);
    }
}

/// Is this an HTML page we should put the picker into? Compressed bodies are left alone (we asked for none).
pub fn wants_injection(headers: &HeaderMap) -> bool {
    let ctype = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let encoded = headers.get(header::CONTENT_ENCODING).and_then(|v| v.to_str().ok()).is_some_and(|e| !e.eq_ignore_ascii_case("identity"));
    ctype.trim_start().to_ascii_lowercase().starts_with("text/html") && !encoded
}

/// The page with the picker script before its last `</body>` (or at the end when there is none).
pub fn inject_picker(html: &[u8]) -> Vec<u8> {
    let tag = format!("<script data-drover-picker>{PICKER_JS}</script>");
    let lower = html.to_ascii_lowercase();
    let at = lower.windows(7).rposition(|w| w == b"</body>").unwrap_or(html.len());
    let mut out = Vec::with_capacity(html.len() + tag.len());
    out.extend_from_slice(&html[..at]);
    out.extend_from_slice(tag.as_bytes());
    out.extend_from_slice(&html[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            m.append(HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v).unwrap());
        }
        m
    }

    #[test]
    fn picker_is_safe_to_inline() {
        assert!(!PICKER_JS.to_ascii_lowercase().contains("</script"));
        // ASCII only: the page's own charset decides how the inlined script is read (a non-UTF-8 page broke "×").
        assert!(PICKER_JS.is_ascii());
        // Both transports: postMessage (proxied iframe) and the Electron window's preload bridge.
        assert!(PICKER_JS.contains("window.__droverBridge") && PICKER_JS.contains("bridge.onMessage"));
        assert!(PICKER_JS.contains("window.parent.postMessage"));
    }

    #[test]
    fn injects_before_last_body_or_appends() {
        let out = String::from_utf8(inject_picker(b"<html><BODY>x</BODY></html>")).unwrap();
        assert!(out.starts_with("<html><BODY>x<script data-drover-picker>"));
        assert!(out.ends_with("</script></BODY></html>"));
        let bare = String::from_utf8(inject_picker(b"<p>hi")).unwrap();
        assert!(bare.starts_with("<p>hi<script data-drover-picker>"));
    }

    #[test]
    fn request_headers_hide_the_proxy() {
        let h = map(&[("host", "127.0.0.1:41000"), ("origin", "http://127.0.0.1:41000"), ("referer", "http://127.0.0.1:41000/a?b"),
                      ("accept-encoding", "gzip"), ("connection", "keep-alive"), ("cookie", "drover_bp_41000=s; sid=1"),
                      ("upgrade", "websocket"), ("x-custom", "1")]);
        let out = upstream_request_headers(&h, 5173, 41000, false);
        assert_eq!(out["host"], "localhost:5173");
        assert_eq!(out["origin"], "http://localhost:5173");
        assert_eq!(out["referer"], "http://localhost:5173/a?b");
        assert_eq!(out["cookie"], "sid=1");
        assert_eq!(out["x-custom"], "1");
        for gone in ["accept-encoding", "connection", "upgrade"] {
            assert!(!out.contains_key(gone), "{gone}");
        }
        let ws = upstream_request_headers(&map(&[("connection", "Upgrade"), ("upgrade", "websocket"), ("cookie", "drover_bp_41000=s")]), 5173, 41000, true);
        assert_eq!(ws["connection"], "Upgrade");
        assert_eq!(ws["upgrade"], "websocket");
        assert!(!ws.contains_key("cookie"));
    }

    #[test]
    fn response_headers_allow_framing_and_keep_redirects_local() {
        let h = map(&[("x-frame-options", "DENY"), ("content-security-policy", "frame-ancestors 'none'"),
                      ("location", "http://localhost:3000/next"), ("transfer-encoding", "chunked"), ("set-cookie", "a=1")]);
        let out = downstream_response_headers(&h, 3000, false);
        assert_eq!(out["location"], "/next");
        assert_eq!(out["set-cookie"], "a=1");
        for gone in ["x-frame-options", "content-security-policy", "transfer-encoding"] {
            assert!(!out.contains_key(gone), "{gone}");
        }
    }

    #[test]
    fn secret_cookie_and_param() {
        assert!(has_secret_cookie(&map(&[("cookie", "a=1; drover_bp_9=abc")]), 9, "abc"));
        assert!(!has_secret_cookie(&map(&[("cookie", "drover_bp_8=abc")]), 9, "abc"));
        assert!(!has_secret_cookie(&map(&[("cookie", "drover_bp_9=abd")]), 9, "abc"));
        assert_eq!(secret_param("x=1&__drover_bp=abc"), Some("abc"));
        assert_eq!(strip_secret_param("x=1&__drover_bp=abc&y=2").as_deref(), Some("x=1&y=2"));
        assert_eq!(strip_secret_param("__drover_bp=abc"), None);
    }

    #[test]
    fn only_plain_html_is_injected() {
        assert!(wants_injection(&map(&[("content-type", "text/html; charset=utf-8")])));
        assert!(!wants_injection(&map(&[("content-type", "text/html"), ("content-encoding", "gzip")])));
        assert!(!wants_injection(&map(&[("content-type", "application/javascript")])));
    }
}
