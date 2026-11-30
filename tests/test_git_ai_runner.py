"""The claude runner against a fake `claude` program (no real model call)."""

from __future__ import annotations

import asyncio
import stat
import sys

import pytest

from drover.git_ai import runner

pytestmark = pytest.mark.skipif(sys.platform == "win32", reason="uses a shell-style fake program")


def _fake(tmp_path, body: str):
    exe = tmp_path / "claude"
    exe.write_text(f"#!{sys.executable}\nimport sys\n{body}\n", encoding="utf-8")
    exe.chmod(exe.stat().st_mode | stat.S_IEXEC)
    return str(exe)


async def test_returns_stdout_and_sends_the_prompt_on_stdin(tmp_path, monkeypatch):
    monkeypatch.setattr(runner, "find_claude", lambda: _fake(tmp_path, "print('got:' + sys.stdin.read())"))
    assert (await runner.run_claude("hello", "k")).strip() == "got:hello"
    assert "k" not in runner._running


async def test_no_claude(monkeypatch):
    monkeypatch.setattr(runner, "find_claude", lambda: None)
    with pytest.raises(runner.DraftError) as e:
        await runner.run_claude("x", "k")
    assert e.value.kind == "no_claude"


async def test_failure_timeout_and_busy(tmp_path, monkeypatch):
    monkeypatch.setattr(runner, "find_claude", lambda: _fake(tmp_path, "sys.stderr.write('boom'); sys.exit(3)"))
    with pytest.raises(runner.DraftError, match="boom"):
        await runner.run_claude("x", "k")
    monkeypatch.setattr(runner, "find_claude", lambda: _fake(tmp_path, "import time; time.sleep(30)"))
    with pytest.raises(runner.DraftError) as e:
        await runner.run_claude("x", "k", timeout=0.3)
    assert e.value.kind == "timeout" and "k" not in runner._running
    first = asyncio.create_task(runner.run_claude("x", "same", timeout=5))
    await asyncio.sleep(0.3)
    with pytest.raises(runner.DraftError) as e:
        await runner.run_claude("x", "same")
    assert e.value.kind == "busy"
    assert runner.cancel("same") is True
    with pytest.raises(runner.DraftError) as e:
        await first
    assert e.value.kind == "cancelled"
    assert runner.cancel("same") is False
