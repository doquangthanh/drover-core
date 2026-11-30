"""PR feedback: parsing canned gh JSON, and the RPC with gh replaced."""

from __future__ import annotations

import pytest

from drover.git_ai import pr_feedback as fb
from drover.rpc import methods_git_ai  # noqa: F401  (registers the methods)
from drover.rpc.rpc_registry import RpcError, registry

ROLLUP = [
    {"__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1"},
    {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "https://ci/2"},
    {"__typename": "CheckRun", "name": "e2e", "status": "IN_PROGRESS", "conclusion": ""},
    {"__typename": "CheckRun", "name": "skipme", "status": "COMPLETED", "conclusion": "SKIPPED"},
    {"__typename": "StatusContext", "context": "ci/legacy", "state": "ERROR", "targetUrl": "https://ci/3"},
    {"__typename": "StatusContext", "context": "ci/ok", "state": "SUCCESS"},
    {"__typename": "StatusContext", "context": "ci/wait", "state": "PENDING"},
]

THREADS = {"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
    {"isResolved": False, "isOutdated": False, "path": "src/a.py", "line": 12,
     "comments": {"nodes": [{"author": {"login": "rev"}, "body": " Please rename this \n"}]}},
    {"isResolved": True, "path": "src/b.py", "line": 3, "comments": {"nodes": [{"author": {"login": "x"}, "body": "done"}]}},
    {"isResolved": False, "isOutdated": True, "path": "src/c.py", "line": None, "originalLine": 40,
     "comments": {"nodes": [{"author": None, "body": "old"}]}},
]}}}}}


def test_check_states():
    states = {c["name"]: c["state"] for c in fb.parse_checks(ROLLUP)}
    assert states == {"build": "failing", "lint": "passing", "e2e": "pending", "skipme": "passing",
                      "ci/legacy": "failing", "ci/ok": "passing", "ci/wait": "pending"}
    assert fb.parse_checks(ROLLUP)[0]["link"] == "https://ci/1" and fb.parse_checks(None) == []


def test_only_unresolved_threads_and_missing_fields():
    got = fb.parse_threads(THREADS)
    assert [(c["path"], c["line"]) for c in got] == [("src/a.py", 12), ("src/c.py", 40)]
    assert got[0] == {"path": "src/a.py", "line": 12, "author": "rev", "body": "Please rename this", "outdated": False}
    assert got[1]["author"] == "" and got[1]["outdated"] is True
    assert fb.parse_threads({}) == []


async def test_rpc_joins_checks_and_comments(monkeypatch):
    calls = []

    async def fake_gh(path, *args):
        calls.append(args)
        if args[0] == "pr":
            import json
            return json.dumps({"number": 7, "url": "https://gh/pr/7", "statusCheckRollup": ROLLUP})
        import json
        return json.dumps(THREADS)

    monkeypatch.setattr(fb, "_gh", fake_gh)
    monkeypatch.setattr(fb.shutil, "which", lambda name: "/usr/bin/gh")
    out = await registry.call(None, "git.pr_feedback", {"path": "/x"})
    assert out["pr"] == {"number": 7, "url": "https://gh/pr/7"}
    assert len(out["checks"]) == 7 and len(out["comments"]) == 2
    assert "n=7" in calls[1]


async def test_rpc_reports_missing_gh_and_missing_pr(monkeypatch):
    monkeypatch.setattr(fb.shutil, "which", lambda name: None)
    with pytest.raises(RpcError) as e:
        await registry.call(None, "git.pr_feedback", {"path": "/x"})
    assert e.value.data == {"kind": "no_gh"}

    async def no_pr(path, *args):
        raise fb.FeedbackError("no_pr", 'no pull requests found for branch "x"')

    monkeypatch.setattr(fb.shutil, "which", lambda name: "/usr/bin/gh")
    monkeypatch.setattr(fb, "_gh", no_pr)
    with pytest.raises(RpcError) as e:
        await registry.call(None, "git.pr_feedback", {"path": "/x"})
    assert e.value.data == {"kind": "no_pr"}
