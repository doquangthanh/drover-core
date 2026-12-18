//! RPC methods `worktree.comment.*`: free-text comments on a whole worktree (they live with the review data).

use std::sync::Arc;

use serde_json::{Value, json};

use super::review::{err, repo};
use crate::ctx::Ctx;
use crate::method;
use crate::review::store::{MAX_COMMENT_CHARS, Note};
use crate::rpc::{MethodSpec, RpcResult, bad, need_str, not_found};

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("worktree.comment.list", "Comments on a worktree (newest last)", "cwd", comment_list),
        method!("worktree.comment.add", "Add a comment to a worktree", "cwd, text", comment_add),
        method!("worktree.comment.delete", "Delete a worktree comment", "cwd, id", comment_delete),
    ]
}

async fn comment_list(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let repo = repo(&p).await?;
    let notes: Vec<Value> = repo.store().read(&repo.key).notes.iter().map(Note::to_json).collect();
    Ok(json!({"comments": notes}))
}

async fn comment_add(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let repo = repo(&p).await?;
    let text = need_str(&p, "text")?.trim().to_string();
    if text.is_empty() || text.chars().count() > MAX_COMMENT_CHARS {
        return Err(bad(format!("text must be 1-{MAX_COMMENT_CHARS} characters")));
    }
    let note = Note::new(&text);
    let out = note.to_json();
    repo.store().update(&repo.key, |t| { t.notes.push(note); Ok(()) }).map_err(err)?;
    Ok(out)
}

async fn comment_delete(_ctx: Arc<Ctx>, p: Value) -> RpcResult {
    let (repo, id) = (repo(&p).await?, need_str(&p, "id")?);
    repo.store().update(&repo.key, |t| {
        let before = t.notes.len();
        t.notes.retain(|n| n.id != id);
        if t.notes.len() == before { Err(format!("not found: comment {id}")) } else { Ok(()) }
    }).map_err(|e| if e.starts_with("not found") { not_found(format!("comment {id}")) } else { err(e) })?;
    Ok(json!({"deleted": true}))
}
