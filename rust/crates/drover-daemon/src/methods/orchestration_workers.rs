//! RPC methods that start, inspect and end workers. Lock order: never hold the orchestration lock while taking the
//! manager's; do the engine step, then the pane step, then the engine step again.

use std::sync::Arc;

use serde_json::{Value, json};

use drover_core::status_tracker::now_secs;

use super::orchestration::{guard, map, need};
use crate::ctx::Ctx;
use crate::manager::Manager;
use crate::manager_panes::NewPane;
use crate::method;
use crate::orchestration::engine::DispatchReq;
use crate::orchestration::mail::NewMessage;
use crate::orchestration::model::{DispatchStatus, MsgKind};
use crate::orchestration::preamble::{AGENTS, coordinator_prompt, pane_slug, plain_word, worker_command, worker_prompt};
use crate::rpc::{E_GENERAL, MethodSpec, RpcError, RpcResult, bad, need_str, opt_i64, opt_str, truthy};

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("orch.run_start", "Create a run and start its coordinator agent in a folder", "objective, repo, agent?, worker_agent?, worktree?", run_start),
        method!("orch.worker_start", "Start a worker for a ready task in its own pane (and worktree)", "task, worktree?: current|new-child|new-top-level, repo?, base?, name?, agent?, model?, effort?, keep_open?, retry_of?, caller?", worker_start),
        method!("orch.worker_show", "A dispatch with its task and pane", "dispatch", worker_show),
        method!("orch.worker_read", "The text of a worker's pane", "dispatch, lines?", worker_read),
        method!("orch.worker_stop", "Stop a running worker (abandon=true only fences the assignment)", "dispatch, abandon?", worker_stop),
        method!("orch.deny", "Decline a worker's permission prompt (Esc) and tell it why; the user is asked first unless the policy lets agents answer prompts", "dispatch, reason, caller?", deny),
        method!("orch.worker_release", "Clean up a settled worker: close its pane", "dispatch", worker_release),
        method!("orch.worker_keep_open", "Keep (or stop keeping) a worker's pane open after it finishes", "dispatch, keep?", worker_keep_open),
        method!("orch.dispatch_show", "The dispatches of a task, and the preamble the worker got", "task, preamble?", dispatch_show),
    ]
}

fn opt(p: &Value, key: &str) -> Option<String> {
    Some(opt_str(p, key)).filter(|s| !s.is_empty())
}

/// `base`, or `base-2`, `base-3`... when a pane already has that name.
fn unique_name(m: &Manager, base: &str) -> String {
    let taken: Vec<String> = m.panes.values().map(|p| p.meta.lock().unwrap().name.clone()).collect();
    (1..1000).map(|n| if n == 1 { base.to_string() } else { format!("{base}-{n}") }).find(|c| !taken.contains(c)).unwrap_or_else(|| base.to_string())
}

async fn worker_start(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let task = need_str(&p, "task")?;
    let agent = opt(&p, "agent").unwrap_or_else(|| "claude".into());
    if !AGENTS.contains(&agent.as_str()) {
        return Err(bad(format!("agent must be one of: {}", AGENTS.join(", "))));
    }
    let model = opt(&p, "model");
    if model.as_deref().is_some_and(|m| !plain_word(m)) {
        return Err(bad("model has characters that are not allowed"));
    }
    let mode = opt(&p, "worktree").unwrap_or_else(|| "current".into());
    if !["current", "new-child", "new-top-level"].contains(&mode.as_str()) {
        return Err(bad("worktree must be current, new-child or new-top-level"));
    }
    let (coordinator, coord_cwd) = {
        let m = ctx.manager.lock().unwrap();
        let c = super::caller_pane(&m, &p);
        let cwd = c.as_ref().and_then(|c| m.panes.get(c)).map(|pane| pane.meta.lock().unwrap().cwd.clone());
        (c, cwd)
    };
    let repo = opt(&p, "repo").or(coord_cwd).ok_or_else(|| bad("say which folder (repo) or run this from the coordinator pane"))?;
    let req = DispatchReq { task: task.clone(), agent: agent.clone(), model: model.clone(), effort: opt(&p, "effort"), worktree: None, pane: None, keep_open: truthy(&p, "keep_open"), retry_of: opt(&p, "retry_of") };
    let disp = ctx.orch.mutate(|e| e.dispatch_start(req, now_secs())).map_err(map)?;
    let undo = || { let _ = ctx.orch.mutate(|e| e.dispatch_unstart(&disp)); };
    let (run, title, spec) = ctx.orch.read(|e| e.task(&task).map(|t| (t.run.clone(), t.title.clone(), t.spec.clone()))).map_err(map)?;
    let slug = pane_slug(&title);
    let cwd = if mode == "current" {
        repo.clone()
    } else {
        let branch = format!("{slug}-{}", disp.trim_start_matches("disp_").chars().take(4).collect::<String>());
        match crate::git::create_worktree(&repo, &branch, &opt_str(&p, "base")).await {
            Ok(info) => info["path"].as_str().unwrap_or("").to_string(),
            Err(e) => { undo(); return Err(RpcError::new(E_GENERAL, e)); }
        }
    };
    let command = worker_command(&agent, model.as_deref(), &worker_prompt(&task, &title, &disp, &spec));
    let spawned = {
        let mut m = ctx.manager.lock().unwrap();
        let name = opt(&p, "name").unwrap_or_else(|| unique_name(&m, &slug));
        let extra_env = vec![("DR_ORCH_RUN".into(), run.clone()), ("DR_ORCH_TASK".into(), task.clone()), ("DR_ORCH_DISPATCH".into(), disp.clone())];
        m.create_pane(NewPane { command, cwd: cwd.clone(), name, parent: coordinator, new_space: mode == "new-top-level", extra_env, ..Default::default() })
    };
    let pane = match spawned {
        Ok(pane) => pane,
        Err(e) => {
            undo();
            if mode != "current" { let _ = crate::git::remove_worktree(&cwd, true).await; }
            return Err(e.policy_rpc());
        }
    };
    let pane_id = pane.id();
    ctx.orch.mutate(|e| { e.dispatch_attach_pane(&disp, &pane_id)?; e.dispatch_set_worktree(&disp, &cwd) }).map_err(map)?;
    Ok(json!({"dispatch": disp, "task": task, "run": run, "pane": pane.to_json(), "cwd": cwd}))
}

async fn worker_show(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = need_str(&p, "dispatch")?;
    let (dispatch, task) = ctx.orch.read(|e| { let d = e.dispatch(&id)?; Ok((d.clone(), e.task(&d.task)?.clone())) }).map_err(map)?;
    let pane = dispatch.pane.as_ref().and_then(|id| ctx.manager.lock().unwrap().panes.get(id).map(|pane| pane.to_json()));
    Ok(json!({"dispatch": dispatch, "task": task, "pane": pane}))
}

fn pane_of(ctx: &Ctx, id: &str) -> Result<String, RpcError> {
    ctx.orch.read(|e| e.dispatch(id).map(|d| d.pane.clone())).map_err(map)?.ok_or_else(|| bad("this dispatch has no pane"))
}

async fn worker_read(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let pane = pane_of(&ctx, &need_str(&p, "dispatch")?)?;
    super::call(ctx, "pane.read", json!({"pane": pane, "lines": opt_i64(&p, "lines", 50)?})).await
}

async fn worker_stop(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = need_str(&p, "dispatch")?;
    let abandon = truthy(&p, "abandon");
    let pane = pane_of(&ctx, &id).ok();
    // Settle the dispatch first so the pane closing is not counted as a second failure.
    let outcome = ctx.orch.mutate(|e| e.dispatch_stop(&id, abandon, now_secs())).map_err(map)?;
    if let (false, Some(pane)) = (abandon, pane) {
        let _ = super::call(ctx, "pane.close", json!({"pane": pane})).await;
    }
    Ok(json!({"outcome": format!("{outcome:?}").to_lowercase()}))
}

async fn worker_release(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = need_str(&p, "dispatch")?;
    let pane = pane_of(&ctx, &id).ok();
    ctx.orch.mutate(|e| e.dispatch_release(&id)).map_err(map)?;
    if let Some(pane) = pane {
        let _ = super::call(ctx, "pane.close", json!({"pane": pane})).await;
    }
    Ok(Value::Null)
}

async fn worker_keep_open(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let keep = crate::rpc::flag(&p, "keep", true);
    ctx.orch.mutate(|e| e.dispatch_keep_open(&need(&p, "dispatch")?, keep)).map_err(map)?;
    Ok(Value::Null)
}

async fn dispatch_show(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let task = need_str(&p, "task")?;
    ctx.orch.read(|e| {
        let t = e.task(&task)?;
        let dispatches: Vec<_> = e.state.dispatches.iter().filter(|d| d.task == task).collect();
        let mut out = json!({"task": t, "dispatches": dispatches});
        if truthy(&p, "preamble") && let Some(last) = dispatches.last() {
            out["preamble"] = json!(worker_prompt(&t.id, &t.title, &last.id, &t.spec));
        }
        Ok(out)
    }).map_err(map)
}

/// From the UI: create the run, then the coordinator pane (first prompt = objective + how to run it), then link them.
async fn run_start(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let objective = need_str(&p, "objective")?;
    let repo = need_str(&p, "repo")?;
    let agent = opt(&p, "agent").unwrap_or_else(|| "claude".into());
    let worker_agent = opt(&p, "worker_agent").unwrap_or_else(|| "claude".into());
    let worktree = opt(&p, "worktree").unwrap_or_else(|| "new-child".into());
    for a in [&agent, &worker_agent] {
        if !AGENTS.contains(&a.as_str()) {
            return Err(bad(format!("agent must be one of: {}", AGENTS.join(", "))));
        }
    }
    if !["current", "new-child", "new-top-level"].contains(&worktree.as_str()) {
        return Err(bad("worktree must be current, new-child or new-top-level"));
    }
    let run = ctx.orch.mutate(|e| e.run_create(&objective, None, now_secs())).map_err(map)?;
    let command = worker_command(&agent, None, &coordinator_prompt(&run, &objective, &worker_agent, &worktree, &repo));
    let spawned = {
        let mut m = ctx.manager.lock().unwrap();
        let name = unique_name(&m, "coordinator");
        m.create_pane(NewPane { command, cwd: repo.clone(), name, extra_env: vec![("DR_ORCH_RUN".into(), run.clone())], ..Default::default() })
    };
    let pane = match spawned {
        Ok(pane) => pane,
        Err(e) => {
            let _ = ctx.orch.mutate(|e| e.run_set_status(&run, crate::orchestration::model::RunStatus::Cancelled));
            return Err(e.policy_rpc());
        }
    };
    let pane_id = pane.id();
    ctx.orch.mutate(|e| e.run_set_coordinator(&run, Some(pane_id.clone()))).map_err(map)?;
    Ok(json!({"run": run, "pane": pane.to_json()}))
}

/// A coordinator declines the prompt a worker waits at: Esc goes through the same policy gate as `dr keys` (by default the
/// user is asked first), then the reason reaches the worker as mail so it carries on another way. There is no `approve`:
/// saying yes to a permission prompt stays with the user.
async fn deny(ctx: Arc<Ctx>, p: Value) -> RpcResult {
    guard(&ctx)?;
    let id = need_str(&p, "dispatch")?;
    let reason = need_str(&p, "reason")?;
    let (pane, run, task, status) = ctx.orch.read(|e| e.dispatch(&id).map(|d| (d.pane.clone(), d.run.clone(), d.task.clone(), d.status))).map_err(map)?;
    let pane = pane.filter(|_| status == DispatchStatus::Active).ok_or_else(|| bad("this worker is not running"))?;
    let blocked = ctx.manager.lock().unwrap().panes.get(&pane).is_some_and(|p| p.state_name() == "blocked");
    if !blocked {
        return Err(bad("this worker is not waiting at a permission prompt"));
    }
    super::call(ctx.clone(), "pane.keys", json!({"pane": pane, "keys": ["esc"], "caller": p.get("caller").cloned().unwrap_or(Value::Null)})).await?;
    let note = NewMessage {
        run: Some(run.clone()), from: format!("run:{run}"), to: format!("dispatch:{id}"), kind: MsgKind::Answer,
        subject: "permission denied".into(), body: reason, task_id: Some(task), dispatch_id: Some(id), options: vec![],
    };
    ctx.orch.mutate(|e| e.send(note, now_secs())).map_err(map)?;
    Ok(json!({"denied": true}))
}
