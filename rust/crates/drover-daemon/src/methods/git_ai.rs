//! RPC methods that draft a commit message / PR text with the user's own claude. Nothing here commits or pushes.
//! Port of `rpc/methods_git_ai.py`.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::ctx::Ctx;
use crate::git_ai::{DraftError, diff_pack, pr_feedback, prompts, runner};
use crate::method;
use crate::rpc::{E_GENERAL, MethodSpec, RpcError, RpcResult, need_str};

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("git.draft_commit", "Draft a commit message for the folder's changes (does not commit)", "path", git_draft_commit),
        method!("git.draft_pr", "Draft a PR title and body for the branch against base (does not open it)", "path, base", git_draft_pr),
        method!("git.draft_cancel", "Stop a running draft for the folder", "path", git_draft_cancel),
        method!("git.pr_feedback", "Failing CI checks and unresolved review comments of the branch's pull request (gh)", "path", git_pr_feedback),
        method!("git.draft_available", "Can this machine draft (is claude installed)?", "", git_draft_available),
    ]
}

fn fail(e: DraftError) -> RpcError {
    RpcError { code: E_GENERAL, message: e.message, data: Some(json!({"kind": e.kind})) }
}

fn git_fail(message: String) -> RpcError {
    RpcError::new(E_GENERAL, message)
}

async fn git_draft_commit(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let path = need_str(&p, "path")?;
    let diff = diff_pack::commit_changes(&path).await.map_err(git_fail)?;
    if diff.text.trim().is_empty() {
        return Err(fail(DraftError::new("nothing", "No changes to describe")));
    }
    let prompt = prompts::commit_prompt(&diff, &diff_pack::recent_subjects(&path).await.map_err(git_fail)?);
    let raw = runner::run_claude(&prompt, &path, runner::TIMEOUT).await.map_err(fail)?;
    Ok(json!({"message": prompts::parse_commit(&raw).map_err(fail)?}))
}

async fn git_draft_pr(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let (path, base) = (need_str(&p, "path")?, need_str(&p, "base")?);
    let diff = diff_pack::branch_changes(&path, &base).await.map_err(git_fail)?;
    let commits = diff_pack::branch_log(&path, &base).await.map_err(git_fail)?;
    if diff.text.trim().is_empty() && commits.is_empty() {
        return Err(fail(DraftError::new("nothing", format!("Nothing on this branch beyond {base}"))));
    }
    let prompt = prompts::pr_prompt(&diff, &commits, &diff_pack::recent_subjects(&path).await.map_err(git_fail)?);
    let raw = runner::run_claude(&prompt, &path, runner::TIMEOUT).await.map_err(fail)?;
    let (title, body) = prompts::parse_pr(&raw).map_err(fail)?;
    Ok(json!({"title": title, "body": body}))
}

async fn git_draft_cancel(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    Ok(json!({"cancelled": runner::cancel(&need_str(&p, "path")?)}))
}

async fn git_draft_available(_ctx: Arc<Ctx>, _p: Value) -> RpcResult {
    Ok(json!({"available": runner::available()}))
}

async fn git_pr_feedback(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    pr_feedback::pr_feedback(&need_str(&p, "path")?).await.map_err(fail)
}
