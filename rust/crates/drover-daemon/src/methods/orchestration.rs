//! RPC methods of orchestration: runs, tasks, mail and gates (workers are in `orchestration_workers.rs`).
//! Behind the `orchestration.enabled` setting (off by default). Names follow Orca's commands.

use std::sync::Arc;

use serde_json::{Value, json};

use drover_core::status_tracker::now_secs;

use crate::ctx::Ctx;
use crate::method;
use crate::orchestration::engine::{EngineError, Outcome, ResetScope, WorkerDone};
use crate::orchestration::mail::{Address, CheckMode, NewMessage, parse_address};
use crate::orchestration::model::{MsgKind, RunStatus, TaskStatus};
use crate::orchestration::supervisor::enabled;
use crate::rpc::{E_BAD_PARAMS, E_GENERAL, E_NOT_FOUND, E_POLICY, MethodSpec, RpcError, RpcResult, bad, need_str, opt_str, truthy};

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("orch.state", "Runs with task counts and unread mail, tasks, dispatches, open gates", "", state),
        method!("orch.run_create", "Start a run (caller = its coordinator pane)", "objective, caller?", run_create),
        method!("orch.run_use", "Make a run the one commands use by default", "run", run_use),
        method!("orch.run_set_status", "Set a run active | done | cancelled", "run, status", run_set_status),
        method!("orch.task_create", "Add a task to a run, optionally depending on other tasks", "run?, title?, spec?, deps?", task_create),
        method!("orch.task_list", "Tasks of a run (ready = only those that can start now)", "run?, ready?", task_list),
        method!("orch.task_update", "Block a task or release a blocked one; set its result", "id, status?, result?", task_update),
        method!("orch.send", "Send mail; type worker_done settles the worker's task (ids default from DR_ORCH_*)", "to? (run:<id>, dispatch:<id> or a group: @all, @idle, @claude, @codex, @worktree:<folder>), type, subject?, body?, task_id?, dispatch_id?, outcome?, files_modified?, run?, caller?", send),
        method!("orch.check", "Read an inbox: consume the oldest unread (default), peek, or all", "run? | dispatch?, mode?, ack?, caller?", check),
        method!("orch.ask", "A worker's question to its coordinator", "question, options?, dispatch?, caller?", ask),
        method!("orch.answer", "Answer a worker's question (first answer wins)", "message, answer", answer),
        method!("orch.gate_create", "Block a task until a decision is recorded", "task, question, options?", gate_create),
        method!("orch.gate_resolve", "Record the decision of a gate (first one wins)", "id, resolution", gate_resolve),
        method!("orch.reset", "Forget tasks, messages or everything (refused while a worker runs, unless force)", "scope, force?", reset),
    ]
}

pub(super) fn guard(ctx: &Ctx) -> Result<(), RpcError> {
    if enabled(ctx) {
        return Ok(());
    }
    Err(RpcError { code: E_POLICY, message: "Orchestration is off: turn it on in Settings (experimental), or set orchestration.enabled = true".into(), data: Some(json!({"kind": "disabled"})) })
}

pub(super) fn map(e: EngineError) -> RpcError {
    let code = match e.kind {
        "not_found" => E_NOT_FOUND,
        "bad_params" => E_BAD_PARAMS,
        _ => E_GENERAL,
    };
    RpcError { code, message: e.message, data: Some(json!({"kind": e.kind})) }
}

/// A list given as a JSON array of strings or as one comma-separated string.
pub(super) fn strs(p: &Value, key: &str) -> Vec<String> {
    match p.get(key) {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    }
}

/// (dispatch, task, run) when the calling pane is an active worker.
pub(super) fn caller_dispatch(ctx: &Ctx, p: &Value) -> Option<(String, String, String)> {
    let pane = p.get("caller").and_then(Value::as_str)?;
    ctx.orch.read(|e| e.dispatch_of_pane(pane).map(|d| (d.id.clone(), d.task.clone(), d.run.clone())))
}

/// `need_str` for use inside an engine closure (its errors are `EngineError`).
pub(super) fn need(p: &Value, key: &str) -> Result<String, EngineError> {
    need_str(p, key).map_err(|e| EngineError { kind: "bad_params", message: e.message })
}

/// Pane id -> state of every pane (for the groups that depend on it, like `@idle`).
pub(super) fn pane_states(ctx: &Ctx) -> std::collections::HashMap<String, String> {
    ctx.manager.lock().unwrap().panes.iter().map(|(id, p)| (id.clone(), p.state_name())).collect()
}

fn opt(p: &Value, key: &str) -> Option<String> {
    Some(opt_str(p, key)).filter(|s| !s.is_empty())
}

async fn state(ctx: Arc<Ctx>, _p: Value) -> RpcResult {
    guard(&ctx)?;
    Ok(ctx.orch.snapshot())
}

async fn run_create(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let coordinator = { let m = ctx.manager.lock().unwrap(); super::caller_pane(&m, &p) };
    let id = ctx.orch.mutate(|e| e.run_create(&need(&p, "objective")?, coordinator, now_secs())).map_err(map)?;
    Ok(json!({"run": id}))
}

async fn run_use(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    ctx.orch.mutate(|e| e.run_use(&need(&p, "run")?)).map_err(map)?;
    Ok(Value::Null)
}

async fn run_set_status(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let status: RunStatus = serde_json::from_value(json!(need_str(&p, "status")?)).map_err(|_| bad("status must be active, done or cancelled"))?;
    ctx.orch.mutate(|e| e.run_set_status(&need(&p, "run")?, status)).map_err(map)?;
    Ok(Value::Null)
}

async fn task_create(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = ctx.orch.mutate(|e| {
        let run = e.resolve_run(opt(&p, "run").as_deref())?;
        e.task_create(&run, &opt_str(&p, "title"), &opt_str(&p, "spec"), &strs(&p, "deps"), now_secs())
    }).map_err(map)?;
    Ok(json!({"task": id}))
}

async fn task_list(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    ctx.orch.read(|e| {
        let run = e.resolve_run(opt(&p, "run").as_deref())?;
        Ok(json!({"run": run, "tasks": e.task_list(&run, truthy(&p, "ready"))}))
    }).map_err(map)
}

async fn task_update(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let status = match opt(&p, "status") {
        Some(s) => Some(serde_json::from_value::<TaskStatus>(json!(s)).map_err(|_| bad("unknown status"))?),
        None => None,
    };
    let result = p.get("result").filter(|r| !r.is_null()).map(|r| match r {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| json!(s)),
        other => other.clone(),
    });
    ctx.orch.mutate(|e| e.task_update(&need(&p, "id")?, status, result)).map_err(map)?;
    Ok(Value::Null)
}

async fn send(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let kind = MsgKind::parse(&need_str(&p, "type")?).ok_or_else(|| bad("unknown message type"))?;
    let me = caller_dispatch(&ctx, &p);
    let now = now_secs();
    if kind == MsgKind::WorkerDone {
        let (task_id, dispatch_id) = match (opt(&p, "task_id"), opt(&p, "dispatch_id")) {
            (Some(t), Some(d)) => (t, d),
            _ => me.map(|(d, t, _)| (t, d)).ok_or_else(|| bad("worker_done needs task_id and dispatch_id (or run it inside the worker)"))?,
        };
        let outcome = Outcome::parse(&need_str(&p, "outcome")?).map_err(map)?;
        let done = WorkerDone { task_id, dispatch_id, outcome, subject: opt_str(&p, "subject"), body: opt_str(&p, "body"), files: strs(&p, "files_modified") };
        ctx.orch.mutate(|e| e.worker_done(done, now)).map_err(map)?;
        return Ok(json!({"ok": true}));
    }
    let to = opt(&p, "to").or_else(|| me.as_ref().map(|(_, _, run)| format!("run:{run}"))).ok_or_else(|| bad("missing parameter: to"))?;
    let from = match &me {
        Some((d, _, _)) => format!("dispatch:{d}"),
        None => format!("run:{}", ctx.orch.read(|e| e.resolve_run(opt(&p, "run").as_deref())).map_err(map)?),
    };
    let is_group = matches!(parse_address(&to), Ok(Address::Group(_)));
    let msg = NewMessage {
        run: opt(&p, "run"), from, to, kind, subject: opt_str(&p, "subject"), body: opt_str(&p, "body"),
        task_id: opt(&p, "task_id"), dispatch_id: opt(&p, "dispatch_id"), options: strs(&p, "options"),
    };
    if is_group {
        // A coordinator is no dispatch: its run is the one named, or the current one (already in `from`).
        let run = msg.from.strip_prefix("run:").map(String::from).or_else(|| msg.run.clone());
        let msg = NewMessage { run, ..msg };
        let states = pane_states(&ctx); // the manager lock is taken and released before the orchestration one
        let ids = ctx.orch.mutate(|e| e.send_group(msg, &states, now)).map_err(map)?;
        return Ok(json!({"messages": ids, "delivered": ids.len()}));
    }
    let id = ctx.orch.mutate(|e| e.send(msg, now)).map_err(map)?;
    Ok(json!({"message": id}))
}

async fn check(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let mode = match opt_str(&p, "mode").as_str() {
        "" | "consume" => CheckMode::Consume,
        "peek" => CheckMode::Peek,
        "all" => CheckMode::All,
        other => return Err(bad(format!("mode must be consume, peek or all, not {other:?}"))),
    };
    let inbox = if let Some(d) = opt(&p, "dispatch") {
        format!("dispatch:{d}")
    } else if let Some(r) = opt(&p, "run") {
        format!("run:{r}")
    } else if let Some((d, _, _)) = caller_dispatch(&ctx, &p) {
        format!("dispatch:{d}")
    } else {
        format!("run:{}", ctx.orch.read(|e| e.resolve_run(None)).map_err(map)?)
    };
    if let Some(id) = opt(&p, "ack") {
        ctx.orch.mutate(|e| e.ack(&id)).map_err(map)?;
    }
    let messages = ctx.orch.mutate(|e| e.check(&inbox, mode)).map_err(map)?;
    let unread = ctx.orch.read(|e| e.unread(&inbox));
    Ok(json!({"inbox": inbox, "messages": messages, "unread": unread}))
}

async fn ask(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let dispatch = opt(&p, "dispatch").or_else(|| caller_dispatch(&ctx, &p).map(|(d, _, _)| d)).ok_or_else(|| bad("missing parameter: dispatch (or run it inside the worker)"))?;
    let id = ctx.orch.mutate(|e| e.ask(&dispatch, &need(&p, "question")?, strs(&p, "options"), now_secs())).map_err(map)?;
    Ok(json!({"message": id, "pending": true}))
}

async fn answer(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    ctx.orch.mutate(|e| e.answer(&need(&p, "message")?, &need(&p, "answer")?, now_secs())).map_err(map)?;
    Ok(Value::Null)
}

async fn gate_create(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = ctx.orch.mutate(|e| e.gate_create(&need(&p, "task")?, &need(&p, "question")?, strs(&p, "options"), now_secs())).map_err(map)?;
    Ok(json!({"gate": id}))
}

async fn gate_resolve(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    ctx.orch.mutate(|e| e.gate_resolve(&need(&p, "id")?, &need(&p, "resolution")?)).map_err(map)?;
    Ok(Value::Null)
}

async fn reset(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let scope = match need_str(&p, "scope")?.as_str() {
        "tasks" => ResetScope::Tasks,
        "messages" => ResetScope::Messages,
        "all" => ResetScope::All,
        other => return Err(bad(format!("scope must be tasks, messages or all, not {other:?}"))),
    };
    ctx.orch.mutate(|e| e.reset(scope, truthy(&p, "force"))).map_err(map)?;
    Ok(Value::Null)
}
