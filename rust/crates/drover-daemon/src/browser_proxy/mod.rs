//! Browser proxy for the web UI's Browser view (Design Mode): shows a dev server of this machine inside Drover.
//!
//! Each opened dev server gets its own listener on a random port, so the page runs at the root of its own origin
//! (root paths like `/src/main.tsx` and the HMR websocket work unchanged) and never shares an origin with the Drover
//! UI (a page cannot read the daemon token or call `/rpc`). Access needs a per-proxy secret: passed once as
//! `?__drover_bp=` it becomes an HttpOnly cookie. Only loopback targets (`target.rs`); idle proxies stop after 30 min.
//!
//! ```text
//! iframe http://<ui host>:<proxy port>/path ──► forward.rs ──► http://127.0.0.1|[::1]:<dev port>/path
//!                                            (HTML: picker.js injected, X-Frame-Options/CSP dropped; ws piped)
//! ```

mod forward;
pub mod rewrite;
pub mod target;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};
use tokio::sync::watch;

use drover_core::status_tracker::now_secs;

/// More than this many open proxies: the least recently used one is closed.
const MAX_OPEN: usize = 8;
const IDLE_SECS: f64 = 30.0 * 60.0;

/// Shared by the listener's handlers.
pub(crate) struct ProxyState {
    pub target_port: u16,
    pub port: u16,
    pub secret: String,
    pub last_used: AtomicU64,
    /// Flips to true when the proxy is closed: running websocket pipes end.
    pub stop: watch::Receiver<bool>,
    /// The dev server answered on ::1 last time (Node binds `localhost` to ::1 only on some systems).
    pub v6: std::sync::atomic::AtomicBool,
}

impl ProxyState {
    pub fn touch(&self) {
        self.last_used.store(now_secs() as u64, Ordering::Relaxed);
    }
}

struct Entry {
    id: String,
    state: Arc<ProxyState>,
    stop: watch::Sender<bool>,
}

static OPEN: LazyLock<Mutex<Vec<Entry>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The daemon's extra address (`--host`, e.g. a Tailscale IP), so a phone reaches the proxy like it reaches the UI.
static EXTRA_HOST: OnceLock<String> = OnceLock::new();

pub fn set_extra_host(host: &str) {
    if !matches!(host, "127.0.0.1" | "localhost" | "") {
        let _ = EXTRA_HOST.set(host.to_string());
    }
}

/// Constant-time compare of a supplied secret.
pub(crate) fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn random_b64(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    getrandom::fill(&mut bytes).expect("os random");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn describe(e: &Entry) -> Value {
    json!({"id": e.id, "port": e.state.port, "target_port": e.state.target_port, "secret": e.state.secret})
}

/// Open (or reuse) the proxy for `target_port`. `daemon_port` is refused as a target: the page must never reach
/// the daemon's own `/rpc` through the proxy.
pub async fn open(target_port: u16, daemon_port: u16) -> Result<Value, String> {
    if target_port == daemon_port {
        return Err("that port is drover-server itself".into());
    }
    {
        let open = OPEN.lock().unwrap();
        if open.iter().any(|e| e.state.port == target_port) {
            return Err("that port is another Drover browser proxy".into());
        }
        if let Some(e) = open.iter().find(|e| e.state.target_port == target_port) {
            e.state.touch();
            return Ok(describe(e));
        }
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| format!("cannot listen: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (stop_tx, stop_rx) = watch::channel(false);
    let state = Arc::new(ProxyState {
        target_port, port, secret: random_b64(24), last_used: AtomicU64::new(0), stop: stop_rx,
        v6: std::sync::atomic::AtomicBool::new(false),
    });
    state.touch();
    let app = forward::router(state.clone());
    spawn_serve(listener, app.clone(), state.stop.clone());
    if let Some(host) = EXTRA_HOST.get() {
        match tokio::net::TcpListener::bind((host.as_str(), port)).await {
            Ok(extra) => spawn_serve(extra, app, state.stop.clone()),
            Err(e) => crate::log::info(&format!("browser proxy: {host}:{port} not reachable from other devices: {e}")),
        }
    }
    tokio::spawn(stop_when_idle(state.clone()));
    let entry = Entry { id: random_b64(9), state, stop: stop_tx };
    let out = describe(&entry);
    let evicted = {
        let mut open = OPEN.lock().unwrap();
        open.push(entry);
        if open.len() > MAX_OPEN {
            let oldest = open.iter().enumerate().min_by_key(|(_, e)| e.state.last_used.load(Ordering::Relaxed)).map(|(i, _)| i);
            oldest.map(|i| open.remove(i))
        } else {
            None
        }
    };
    if let Some(e) = evicted {
        let _ = e.stop.send(true);
    }
    Ok(out)
}

fn spawn_serve(listener: tokio::net::TcpListener, app: axum::Router, mut stop: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).with_graceful_shutdown(async move { let _ = stop.wait_for(|s| *s).await; }).await;
    });
}

async fn stop_when_idle(state: Arc<ProxyState>) {
    let mut stop = state.stop.clone();
    loop {
        tokio::select! {
            _ = stop.wait_for(|s| *s) => return,
            _ = tokio::time::sleep(Duration::from_secs(60)) => {}
        }
        if now_secs() - state.last_used.load(Ordering::Relaxed) as f64 > IDLE_SECS {
            close_where(|e| Arc::ptr_eq(&e.state, &state));
            return;
        }
    }
}

fn close_where(pred: impl Fn(&Entry) -> bool) -> bool {
    let gone: Vec<Entry> = {
        let mut open = OPEN.lock().unwrap();
        let (gone, keep) = std::mem::take(&mut *open).into_iter().partition(|e| pred(e));
        *open = keep;
        gone
    };
    for e in &gone {
        let _ = e.stop.send(true);
    }
    !gone.is_empty()
}

/// Close the proxy `id`. False when it was not open (already idle-closed, say).
pub fn close(id: &str) -> bool {
    close_where(|e| e.id == id)
}

/// Open proxies, newest last.
pub fn list() -> Value {
    Value::Array(OPEN.lock().unwrap().iter().map(describe).collect())
}

#[cfg(test)]
#[path = "proxy_tests.rs"]
mod proxy_tests;
