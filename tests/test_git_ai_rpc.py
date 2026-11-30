"""git.draft_* RPCs and git.pr text arguments, with the model replaced by a stub."""

from __future__ import annotations

import pytest
from git_helpers import run_git

from drover.git_ai import runner
from drover.rpc import methods_git_ai, methods_git_fs  # noqa: F401  (registers the methods)
from drover.rpc.rpc_registry import RpcError, registry


async def _call(name, **params):
    return await registry.call(None, name, params)


@pytest.fixture
def model(monkeypatch):
    seen = {}

    async def fake(prompt, key, timeout=60.0):
        seen["prompt"], seen["key"] = prompt, key
        return seen.get("answer", "fix: stub message")

    monkeypatch.setattr(runner, "run_claude", fake)
    return seen


async def test_draft_commit_returns_message_and_sends_the_diff(git_repo, model):
    (git_repo / "a.py").write_text("x = 1\n", encoding="utf-8")
    out = await _call("git.draft_commit", path=str(git_repo))
    assert out == {"message": "fix: stub message"}
    assert "+x = 1" in model["prompt"] and model["key"] == str(git_repo)
    assert run_git(git_repo, "log", "--format=%s").strip() == "init"  # nothing was committed


async def test_draft_commit_with_no_changes(git_repo, model):
    with pytest.raises(RpcError) as e:
        await _call("git.draft_commit", path=str(git_repo))
    assert e.value.data == {"kind": "nothing"}


async def test_draft_pr_splits_title_and_body(git_repo, model):
    run_git(git_repo, "checkout", "-b", "dr/t")
    (git_repo / "f.py").write_text("a = 1\n", encoding="utf-8")
    run_git(git_repo, "add", "-A")
    run_git(git_repo, "commit", "-m", "feat: f")
    model["answer"] = "Add f\n\n## Summary\n- f\n"
    out = await _call("git.draft_pr", path=str(git_repo), base="main")
    assert out["title"] == "Add f" and out["body"].startswith("## Summary")
    assert "- feat: f" in model["prompt"]


async def test_no_claude_is_reported_with_a_kind(git_repo, monkeypatch):
    (git_repo / "a.py").write_text("x\n", encoding="utf-8")
    monkeypatch.setattr(runner, "find_claude", lambda: None)
    with pytest.raises(RpcError) as e:
        await _call("git.draft_commit", path=str(git_repo))
    assert e.value.data == {"kind": "no_claude"}


async def test_available_and_cancel(monkeypatch):
    monkeypatch.setattr(runner, "find_claude", lambda: "/x/claude")
    assert await _call("git.draft_available") == {"available": True}
    assert await _call("git.draft_cancel", path="/nowhere") == {"cancelled": False}


def test_pr_text_args():
    assert methods_git_fs._pr_text_args({}) == ["--fill"]
    assert methods_git_fs._pr_text_args({"title": "  "}) == ["--fill"]
    assert methods_git_fs._pr_text_args({"title": "T", "body": "B"}) == ["--title", "T", "--body", "B"]
