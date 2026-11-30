"""What a pull request still needs: failing CI checks and unresolved review threads, read with the GitHub CLI.

Read-only. `gh` is asked twice (`pr view` for the checks, `api graphql` for the review threads); the parsing is separate
so it can be tested with canned JSON."""

from __future__ import annotations

import asyncio
import json
import shutil

from drover.git.worktree_service import NO_CONSOLE

THREADS_QUERY = (
    "query($owner:String!,$repo:String!,$n:Int!){repository(owner:$owner,name:$repo){pullRequest(number:$n){"
    "reviewThreads(first:50){nodes{isResolved isOutdated path line originalLine "
    "comments(first:1){nodes{author{login} body}}}}}}}"
)
_FAILING = {"FAILURE", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE", "ERROR"}
_PASSING = {"SUCCESS", "NEUTRAL", "SKIPPED"}
MAX_COMMENTS = 30


class FeedbackError(Exception):
    """kind: no_gh | no_pr | failed"""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


def check_state(item: dict) -> str:
    """failing | pending | passing for one entry of `statusCheckRollup` (a check run or a commit status)."""
    if item.get("__typename") == "StatusContext":
        state = str(item.get("state") or "").upper()
    elif str(item.get("status") or "").upper() != "COMPLETED":
        return "pending"
    else:
        state = str(item.get("conclusion") or "").upper()
    return "failing" if state in _FAILING else "passing" if state in _PASSING else "pending"


def parse_checks(rollup: list[dict] | None) -> list[dict]:
    return [{"name": str(i.get("name") or i.get("context") or "check"), "state": check_state(i),
             "link": str(i.get("detailsUrl") or i.get("targetUrl") or "")} for i in rollup or []]


def parse_threads(data: dict) -> list[dict]:
    """Unresolved review threads as {path, line, author, body, outdated}."""
    nodes = (((data.get("data") or {}).get("repository") or {}).get("pullRequest") or {}).get("reviewThreads", {}).get("nodes") or []
    out = []
    for t in nodes:
        if t.get("isResolved"):
            continue
        first = ((t.get("comments") or {}).get("nodes") or [{}])[0]
        out.append({"path": t.get("path") or "", "line": t.get("line") or t.get("originalLine") or 0,
                    "author": (first.get("author") or {}).get("login") or "", "body": str(first.get("body") or "").strip(),
                    "outdated": bool(t.get("isOutdated"))})
    return out[:MAX_COMMENTS]


async def _gh(path: str, *args: str) -> str:
    proc = await asyncio.create_subprocess_exec(
        "gh", *args, cwd=path, stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE, **NO_CONSOLE)
    out, err = await proc.communicate()
    if proc.returncode != 0:
        text = err.decode("utf-8", "replace").strip()
        raise FeedbackError("no_pr" if "no pull requests found" in text else "failed", text or f"gh {args[0]} failed")
    return out.decode("utf-8", "replace")


async def pr_feedback(path: str) -> dict:
    """{pr: {number, url}, checks: [...], comments: [...]} for the pull request of the folder's branch."""
    if not shutil.which("gh"):
        raise FeedbackError("no_gh", "GitHub CLI (gh) is not installed")
    view = json.loads(await _gh(path, "pr", "view", "--json", "number,url,statusCheckRollup"))
    threads = json.loads(await _gh(
        path, "api", "graphql", "-f", f"query={THREADS_QUERY}", "-F", "owner={owner}", "-F", "repo={repo}", "-F", f"n={view['number']}"))
    return {"pr": {"number": view["number"], "url": view.get("url", "")},
            "checks": parse_checks(view.get("statusCheckRollup")), "comments": parse_threads(threads)}
