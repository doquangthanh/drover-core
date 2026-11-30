"""RPC methods that draft a commit message / PR text with the user's own claude. Nothing here commits or pushes."""

from __future__ import annotations

from drover.git import worktree_service as wt
from drover.git_ai import diff_pack, pr_feedback, prompts, runner
from drover.rpc.rpc_registry import E_GENERAL, RpcError, need, registry


async def _draft(path: str, build, parse):
    try:
        raw = await runner.run_claude(await build(), key=path)
        return parse(raw)
    except runner.DraftError as exc:
        raise RpcError(E_GENERAL, str(exc), {"kind": exc.kind}) from exc
    except wt.GitError as exc:
        raise RpcError(E_GENERAL, str(exc)) from exc
    except OSError as exc:
        raise RpcError(E_GENERAL, f"git cannot run here: {exc}") from exc


@registry.method("git.draft_commit", "Draft a commit message for the folder's changes (does not commit)", "path")
async def git_draft_commit(ctx, p: dict) -> dict:
    path = need(p, "path")

    async def build() -> str:
        diff = await diff_pack.commit_changes(path)
        if not diff.text.strip():
            raise runner.DraftError("nothing", "No changes to describe")
        return prompts.commit_prompt(diff, await diff_pack.recent_subjects(path))

    return {"message": await _draft(path, build, prompts.parse_commit)}


@registry.method("git.draft_pr", "Draft a PR title and body for the branch against base (does not open it)", "path, base")
async def git_draft_pr(ctx, p: dict) -> dict:
    path, base = need(p, "path"), need(p, "base")

    async def build() -> str:
        diff = await diff_pack.branch_changes(path, base)
        commits = await diff_pack.branch_log(path, base)
        if not diff.text.strip() and not commits:
            raise runner.DraftError("nothing", f"Nothing on this branch beyond {base}")
        return prompts.pr_prompt(diff, commits, await diff_pack.recent_subjects(path))

    title, body = await _draft(path, build, prompts.parse_pr)
    return {"title": title, "body": body}


@registry.method("git.draft_cancel", "Stop a running draft for the folder", "path")
async def git_draft_cancel(ctx, p: dict) -> dict:
    return {"cancelled": runner.cancel(need(p, "path"))}


@registry.method("git.draft_available", "Can this machine draft (is claude installed)?", "")
async def git_draft_available(ctx, p: dict) -> dict:
    return {"available": runner.find_claude() is not None}


@registry.method("git.pr_feedback", "Failing CI checks and unresolved review comments of the branch's pull request (gh)", "path")
async def git_pr_feedback(ctx, p: dict) -> dict:
    try:
        return await pr_feedback.pr_feedback(need(p, "path"))
    except pr_feedback.FeedbackError as exc:
        raise RpcError(E_GENERAL, str(exc), {"kind": exc.kind}) from exc
    except OSError as exc:
        raise RpcError(E_GENERAL, f"gh cannot run here: {exc}") from exc
