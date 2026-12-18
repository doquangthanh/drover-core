//! `dr browser …`: an agent drives the Browser page of its space in the Drover desktop (Electron) window: open,
//! screenshot, console / network log, DOM outline, click, type. The daemon cannot reach that page, so it forwards the
//! request to the UI clients as a `browser_agent` event; the Electron window runs it (a fixed list of actions,
//! selectors passed as data) and answers with `browser.agent_reply`. With no such window the call times out with a
//! clear message.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::ctx::Ctx;
use crate::manager::Manager;
use crate::method;
use crate::methods::caller_pane;
use crate::rpc::{E_GENERAL, E_TIMEOUT, MethodSpec, RpcError, RpcResult, bad, need_str, opt_f64, opt_str};

pub const ACTIONS: &[&str] = &["open", "reload", "back", "forward", "url", "screenshot", "console", "network", "dom", "click", "type"];

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("browser.agent", "Drive the space's Browser page in the desktop window (dr browser)", "action, args?, space?, timeout?, caller?", browser_agent),
        method!("browser.agent_reply", "The desktop window's answer to a browser.agent request", "id, result?, error?", browser_agent_reply),
    ]
}

/// Requests waiting for the window: id -> where the answer goes.
static PENDING: LazyLock<Mutex<HashMap<String, oneshot::Sender<Value>>>> = LazyLock::new(Default::default);
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The action and its arguments, checked (an unknown action never reaches the window).
pub fn check_request(p: &Value) -> Result<(String, Value), RpcError> {
    let action = need_str(p, "action")?;
    if !ACTIONS.contains(&action.as_str()) {
        return Err(bad(format!("unknown browser action '{action}' (one of: {})", ACTIONS.join(", "))));
    }
    let args = match p.get("args") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => return Err(bad("args must be an object")),
    };
    Ok((action, args))
}

/// The space whose page is meant: `space` when given, else the calling pane's space.
pub fn space_for(m: &Manager, p: &Value) -> Result<String, RpcError> {
    let given = opt_str(p, "space");
    if !given.is_empty() {
        return if m.spaces.contains_key(&given) { Ok(given) } else { Err(bad(format!("no space '{given}'"))) };
    }
    caller_pane(m, p)
        .and_then(|id| m.panes.get(&id).map(|pane| pane.meta.lock().unwrap().space_id.clone()))
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("run `dr browser` inside a drover pane, or pass --space"))
}

/// Hand the window's answer to the waiting request. False when nobody waits (timed out, or a second window).
pub fn deliver(id: &str, answer: Value) -> bool {
    PENDING.lock().unwrap().remove(id).is_some_and(|tx| tx.send(answer).is_ok())
}

/// The waiting request's result: the window's `result`, or its `error` as an RPC error.
pub fn outcome(answer: Value) -> RpcResult {
    match answer.get("error").and_then(Value::as_str).filter(|e| !e.is_empty()) {
        Some(err) => Err(RpcError::new(E_GENERAL, err.to_string())),
        None => Ok(answer.get("result").cloned().unwrap_or(Value::Null)),
    }
}

async fn browser_agent(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let (action, args) = check_request(&p)?;
    let space = space_for(&ctx.manager.lock().unwrap(), &p)?;
    let timeout = opt_f64(&p, "timeout", 30.0)?.clamp(1.0, 120.0);
    let id = format!("ba{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let (tx, rx) = oneshot::channel();
    PENDING.lock().unwrap().insert(id.clone(), tx);
    ctx.hub.emit("browser_agent", json!({"id": id, "space": space, "action": action, "args": args}));
    let answer = tokio::time::timeout(Duration::from_secs_f64(timeout), rx).await;
    PENDING.lock().unwrap().remove(&id);
    match answer {
        Ok(Ok(a)) => outcome(a),
        _ => Err(RpcError::new(E_TIMEOUT, format!(
            "no answer from the Drover desktop window after {timeout:.0}s: open the Drover app on this machine (the Browser runs there)"))),
    }
}

async fn browser_agent_reply(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let id = need_str(&p, "id")?;
    let answer = json!({"result": p.get("result").cloned().unwrap_or(Value::Null), "error": p.get("error").cloned().unwrap_or(Value::Null)});
    Ok(json!({"delivered": deliver(&id, answer)}))
}

#[cfg(test)]
#[path = "browser_agent_tests.rs"]
mod tests;
