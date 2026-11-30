"""`dr orchestration`: parser shape, the RPC each command sends, output formats and the wait loops. No daemon is contacted."""

from __future__ import annotations

import io
import json

import pytest

from drover.cli import cli_commands_orchestration as orch
from drover.cli.cli_main import build_parser, main


class FakeDaemon:
    """Records every call; `replies` maps a method to a result, or to a list of results used in turn."""

    def __init__(self, replies: dict | None = None):
        self.calls: list[tuple[str, dict]] = []
        self.replies = replies or {}

    def __call__(self, method: str, params: dict | None = None, timeout: float = 30, autostart: bool = True):
        self.calls.append((method, dict(params or {})))
        reply = self.replies.get(method, {})
        if isinstance(reply, list):
            return reply.pop(0) if len(reply) > 1 else reply[0]
        return reply


@pytest.fixture
def daemon(monkeypatch):
    fake = FakeDaemon()
    monkeypatch.setattr(orch, "call", fake)
    return fake


def run_cli(argv: list[str]) -> int:
    args = build_parser().parse_args(argv)
    return orch.cmd_orchestration(args)


def test_lists_accept_commas_and_json_arrays():
    assert orch.parse_list("a, b ,,c") == ["a", "b", "c"]
    assert orch.parse_list('["a","b"]') == ["a", "b"]
    assert orch.parse_list("") == []
    with pytest.raises(ValueError):
        orch.parse_list("[1,2")  # not valid JSON


def test_the_alias_and_defaults_parse():
    p = build_parser()
    a = p.parse_args(["orch", "worker-start", "--task", "t1"])
    assert (a.cmd, a.orch_cmd, a.worktree, a.agent, a.keep_open) == ("orch", "worker-start", "current", "claude", False)
    b = p.parse_args(["orchestration", "send", "--type", "worker_done", "--outcome", "succeeded"])
    assert (b.mtype, b.outcome, b.json, b.full) == ("worker_done", "succeeded", False, False)


@pytest.mark.parametrize("argv", [
    ["orch"], ["orch", "check", "--peek", "--all"], ["orch", "reset"], ["orch", "send", "--type", "nonsense"],
    ["orch", "worker-start"], ["orch", "deny", "--dispatch", "d1"], ["orch", "task-update", "--id", "t", "--status", "completed"],
])
def test_bad_command_lines_are_refused(argv, capsys):
    with pytest.raises(SystemExit) as exc:
        build_parser().parse_args(argv)
    assert exc.value.code == 2


CASES = [
    (["run-create", "--objective", "ship it"], "orch.run_create", {"objective": "ship it"}),
    (["run-list"], "orch.state", {}),
    (["run-use", "--run", "run_1"], "orch.run_use", {"run": "run_1"}),
    (["task-create", "--spec", "do it", "--task-title", "T", "--deps", "a,b", "--run", "run_1"], "orch.task_create",
     {"title": "T", "spec": "do it", "deps": ["a", "b"], "run": "run_1"}),
    (["task-create", "--spec", "only a spec"], "orch.task_create", {"spec": "only a spec", "deps": []}),
    (["task-list", "--ready"], "orch.task_list", {"ready": True}),
    (["task-update", "--id", "t1", "--status", "blocked", "--result", '{"why": "creds"}'], "orch.task_update",
     {"id": "t1", "status": "blocked", "result": '{"why": "creds"}'}),
    (["worker-start", "--task", "t1", "--worktree", "new-child", "--model", "opus", "--keep-open", "--retry-of", "d0"], "orch.worker_start",
     {"task": "t1", "worktree": "new-child", "agent": "claude", "model": "opus", "keep_open": True, "retry_of": "d0"}),
    (["worker-show", "--dispatch", "d1"], "orch.worker_show", {"dispatch": "d1"}),
    (["worker-read", "--dispatch", "d1", "--limit", "20"], "orch.worker_read", {"dispatch": "d1", "lines": 20}),
    (["worker-stop", "--dispatch", "d1"], "orch.worker_stop", {"dispatch": "d1", "abandon": False}),
    (["worker-abandon", "--dispatch", "d1"], "orch.worker_stop", {"dispatch": "d1", "abandon": True}),
    (["worker-release", "--dispatch", "d1"], "orch.worker_release", {"dispatch": "d1"}),
    (["worker-keep-open", "--dispatch", "d1"], "orch.worker_keep_open", {"dispatch": "d1"}),
    (["send", "--type", "worker_done", "--outcome", "failed", "--subject", "s", "--body", "b", "--task-id", "t1", "--dispatch-id", "d1",
      "--files-modified", "a.rs,b.rs"], "orch.send",
     {"type": "worker_done", "outcome": "failed", "subject": "s", "body": "b", "task_id": "t1", "dispatch_id": "d1", "files_modified": ["a.rs", "b.rs"]}),
    (["send", "--to", "@idle", "--subject", "free?"], "orch.send", {"to": "@idle", "type": "status", "subject": "free?"}),
    (["check", "--run", "run_1"], "orch.check", {"mode": "consume", "run": "run_1"}),
    (["check", "--peek", "--dispatch", "d1", "--ack", "msg_1"], "orch.check", {"mode": "peek", "dispatch": "d1", "ack": "msg_1"}),
    (["check", "--all"], "orch.check", {"mode": "all"}),
    (["answer", "--message", "msg_1", "--answer", "yes"], "orch.answer", {"message": "msg_1", "answer": "yes"}),
    (["gate-create", "--task", "t1", "--question", "ok?", "--options", '["yes","no"]'], "orch.gate_create",
     {"task": "t1", "question": "ok?", "options": ["yes", "no"]}),
    (["gate-resolve", "--id", "g1", "--resolution", "yes"], "orch.gate_resolve", {"id": "g1", "resolution": "yes"}),
    (["dispatch-show", "--task", "t1", "--preamble"], "orch.dispatch_show", {"task": "t1", "preamble": True}),
    (["deny", "--dispatch", "d1", "--reason", "edit it yourself"], "orch.deny", {"dispatch": "d1", "reason": "edit it yourself"}),
    (["reset", "--tasks"], "orch.reset", {"scope": "tasks", "force": False}),
    (["reset", "--all", "--force"], "orch.reset", {"scope": "all", "force": True}),
]

REPLIES = {
    "orch.run_create": {"run": "run_1"}, "orch.state": {"runs": [], "current_run": None}, "orch.task_create": {"task": "t1"},
    "orch.task_list": {"run": "run_1", "tasks": []}, "orch.worker_start": {"dispatch": "d1", "task": "t1", "run": "run_1", "cwd": "/w", "pane": {"name": "w"}},
    "orch.worker_show": {"dispatch": {"id": "d1", "status": "active", "attempt": 1, "agent": "claude", "worktree": None},
                         "task": {"id": "t1", "status": "dispatched", "title": "T"}, "pane": None},
    "orch.worker_read": {"text": "screen"}, "orch.worker_stop": {"outcome": "retry"}, "orch.gate_create": {"gate": "g1"}, "orch.deny": {"denied": True},
    "orch.check": {"messages": [], "unread": 0}, "orch.dispatch_show": {"task": {"id": "t1", "status": "ready", "title": "T", "attempts": 0}, "dispatches": []},
}


@pytest.mark.parametrize("argv, method, params", CASES, ids=[" ".join(c[0][:2]) for c in CASES])
def test_each_command_sends_one_rpc_with_only_what_was_given(argv, method, params, monkeypatch, capsys):
    fake = FakeDaemon(REPLIES)
    monkeypatch.setattr(orch, "call", fake)
    assert run_cli(["orch", *argv]) == 0
    assert fake.calls[-1] == (method, params)
    assert capsys.readouterr().out.strip()  # always says something


def test_the_run_stop_command_defaults_to_the_current_run(monkeypatch, capsys):
    fake = FakeDaemon({"orch.state": {"current_run": "run_9"}})
    monkeypatch.setattr(orch, "call", fake)
    assert run_cli(["orch", "run-stop"]) == 0
    assert fake.calls[-1] == ("orch.run_set_status", {"run": "run_9", "status": "done"})
    assert "run run_9 is done" in capsys.readouterr().out


def test_a_report_body_can_come_from_stdin(daemon, monkeypatch):
    monkeypatch.setattr("sys.stdin", io.StringIO("long\nreport\n"))
    run_cli(["orch", "send", "--type", "worker_done", "--outcome", "succeeded", "--body", "-"])
    assert daemon.calls[-1][1]["body"] == "long\nreport"


def test_output_is_short_text_one_line_json_or_pretty_json(monkeypatch, capsys):
    monkeypatch.setattr(orch, "call", FakeDaemon({"orch.run_create": {"run": "run_1"}}))
    run_cli(["orch", "run-create", "--objective", "x"])
    text = capsys.readouterr().out
    assert text.startswith("run run_1 created") and text.rstrip().splitlines()[-1].startswith("next:")
    run_cli(["orch", "run-create", "--objective", "x", "--json"])
    assert json.loads(capsys.readouterr().out) == {"ok": True, "result": {"run": "run_1"}}
    run_cli(["orch", "run-create", "--objective", "x", "--full"])
    assert json.loads(capsys.readouterr().out) == {"run": "run_1"}


def test_check_prints_each_message_with_its_ids_and_a_hint_for_questions(monkeypatch, capsys):
    msgs = [{"id": "msg_1", "kind": "worker_done", "subject": "done t1", "body": "did it", "outcome": "succeeded", "task_id": "t1",
             "dispatch_id": "d1", "files": ["a.rs"], "options": []},
            {"id": "msg_2", "kind": "question", "subject": "t2 asks", "body": "Shared or page?", "task_id": "t2", "dispatch_id": "d2",
             "files": [], "options": ["shared", "page-only"]}]
    monkeypatch.setattr(orch, "call", FakeDaemon({"orch.check": {"messages": msgs, "unread": 2}}))
    run_cli(["orch", "check"])
    out = capsys.readouterr().out
    assert "[worker_done] done t1 (t1, d1)" in out and "outcome: succeeded" in out and "files: a.rs" in out
    assert "options: shared, page-only" in out and "dr orchestration answer --message msg_2" in out
    assert "unread: 2" in out and "run check again" in out


def test_check_wait_polls_until_a_message_arrives(monkeypatch, capsys):
    msg = {"id": "m", "kind": "status", "subject": "hi", "body": "", "files": [], "options": []}
    fake = FakeDaemon({"orch.check": [{"messages": [], "unread": 0}, {"messages": [], "unread": 0}, {"messages": [msg], "unread": 0}]})
    sleeps = []
    monkeypatch.setattr(orch, "call", fake)
    monkeypatch.setattr(orch.time, "sleep", sleeps.append)
    assert run_cli(["orch", "check", "--wait"]) == 0
    assert len(fake.calls) == 3 and len(sleeps) == 2
    assert "[status] hi" in capsys.readouterr().out


def test_check_wait_gives_up_at_the_timeout(monkeypatch, capsys):
    fake = FakeDaemon({"orch.check": {"messages": [], "unread": 0}})
    ticks = iter([0.0, 1.0, 100.0, 200.0])
    monkeypatch.setattr(orch, "call", fake)
    monkeypatch.setattr(orch.time, "sleep", lambda s: None)
    monkeypatch.setattr(orch.time, "monotonic", lambda: next(ticks))
    assert run_cli(["orch", "check", "--wait", "--timeout", "10"]) == 0
    assert "No messages." in capsys.readouterr().out


def test_ask_without_wait_returns_at_once(daemon, capsys):
    daemon.replies["orch.ask"] = {"message": "msg_7", "pending": True}
    assert run_cli(["orch", "ask", "--question", "Shared?", "--options", "shared,page-only"]) == 0
    assert daemon.calls == [("orch.ask", {"question": "Shared?", "options": ["shared", "page-only"]})]
    assert "msg_7" in capsys.readouterr().out


def test_ask_wait_shows_other_mail_and_returns_the_answer(monkeypatch, capsys):
    status = {"id": "m1", "kind": "status", "subject": "fyi", "body": "", "files": [], "options": []}
    answer = {"id": "m2", "kind": "answer", "subject": "answer", "body": "page-only", "files": [], "options": []}
    fake = FakeDaemon({"orch.ask": {"message": "q", "pending": True},
                       "orch.check": [{"messages": []}, {"messages": [status]}, {"messages": [answer]}]})
    monkeypatch.setattr(orch, "call", fake)
    monkeypatch.setattr(orch.time, "sleep", lambda s: None)
    assert run_cli(["orch", "ask", "--question", "?", "--wait"]) == 0
    out = capsys.readouterr().out
    assert "[status] fyi" in out and out.rstrip().endswith("page-only")


def test_ask_wait_times_out_with_exit_code_2(monkeypatch, capsys):
    fake = FakeDaemon({"orch.ask": {"message": "q"}, "orch.check": {"messages": []}})
    ticks = iter([0.0, 1.0, 999.0])
    monkeypatch.setattr(orch, "call", fake)
    monkeypatch.setattr(orch.time, "sleep", lambda s: None)
    monkeypatch.setattr(orch.time, "monotonic", lambda: next(ticks))
    assert run_cli(["orch", "ask", "--question", "?", "--wait", "--timeout", "5"]) == 2
    assert "No answer yet" in capsys.readouterr().err


def test_a_refused_call_exits_with_the_daemons_code(monkeypatch, capsys):
    from drover.daemon.daemon_client import RpcFailure

    def refuse(*_a, **_k):
        raise RpcFailure(4, "Orchestration is off: turn it on in Settings (experimental)")

    monkeypatch.setattr(orch, "call", refuse)
    with pytest.raises(SystemExit) as exc:
        main(["orch", "run-list"])
    assert exc.value.code == 4
    assert "Orchestration is off" in capsys.readouterr().err


@pytest.mark.parametrize("reply, expect", [
    ({"messages": ["m1", "m2"], "delivered": 2}, "sent to 2 workers"),
    ({"messages": ["m1"], "delivered": 1}, "sent to 1 worker"),
    ({"messages": [], "delivered": 0}, "no running worker matches that group"),
    ({"message": "m1"}, "message sent"),
])
def test_a_message_to_a_group_says_how_many_workers_got_it(reply, expect, monkeypatch, capsys):
    monkeypatch.setattr(orch, "call", FakeDaemon({"orch.send": reply}))
    assert run_cli(["orch", "send", "--to", "@idle", "--subject", "x"]) == 0
    assert expect in capsys.readouterr().out
