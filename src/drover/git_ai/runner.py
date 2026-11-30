"""Run the user's own `claude -p` once, with no tools, from an empty folder (so no project notes or hooks add noise)."""

from __future__ import annotations

import asyncio
import shutil
import tempfile
from dataclasses import dataclass

from drover.chat.claude_locator import find_claude_exe
from drover.git.worktree_service import NO_CONSOLE

TIMEOUT = 60.0


class DraftError(Exception):
    """kind: no_claude | busy | timeout | cancelled | failed | empty | nothing"""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(message)
        self.kind = kind


@dataclass
class _Job:
    proc: asyncio.subprocess.Process
    cancelled: bool = False


_running: dict[str, _Job] = {}


def find_claude() -> str | None:
    return find_claude_exe() or shutil.which("claude")


def cancel(key: str) -> bool:
    job = _running.get(key)
    if not job:
        return False
    job.cancelled = True
    job.proc.kill()
    return True


async def run_claude(prompt: str, key: str, timeout: float = TIMEOUT) -> str:
    """Answer of one `claude -p` call. One call per `key` (the folder) at a time."""
    exe = find_claude()
    if not exe:
        raise DraftError("no_claude", "Claude Code was not found on this machine (install it or put `claude` on PATH)")
    if key in _running:
        raise DraftError("busy", "A draft is already running for this folder")
    args = [exe, "-p", "--output-format", "text", "--tools", "", "--no-session-persistence",
            "--disable-slash-commands", "--strict-mcp-config"]
    with tempfile.TemporaryDirectory() as cwd:
        proc = await asyncio.create_subprocess_exec(
            *args, cwd=cwd, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE, **NO_CONSOLE)
        job = _running[key] = _Job(proc)
        try:
            out, err = await asyncio.wait_for(proc.communicate(prompt.encode("utf-8")), timeout)
        except TimeoutError:
            proc.kill()
            await proc.wait()
            raise DraftError("timeout", f"Claude did not answer within {int(timeout)} s") from None
        finally:
            _running.pop(key, None)
    if job.cancelled:
        raise DraftError("cancelled", "Draft cancelled")
    if proc.returncode != 0:
        raise DraftError("failed", err.decode("utf-8", "replace").strip()[-500:] or "claude exited with an error")
    return out.decode("utf-8", "replace")
