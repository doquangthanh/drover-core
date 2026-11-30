"""`dr orchestration` (alias `dr orch`): runs, tasks, workers, mail and gates, like Orca's Orchestrate.

A coordinator makes a run, adds tasks (with dependencies), starts a worker for each ready task and ends its turn; the
daemon wakes it when a worker reports, asks or waits at a prompt. A worker reports once with `send --type worker_done`.
Off unless the daemon setting `orchestration.enabled` is true."""

from __future__ import annotations

import json
import sys
import time

from drover.cli import cli_orchestration_format as fmt
from drover.daemon.daemon_client import call

POLL_SECONDS = 2.0
MESSAGE_TYPES = ["status", "dispatch", "worker_done", "escalation", "question", "answer", "heartbeat"]


def parse_list(value: str) -> list[str]:
    """`a,b`, or a JSON array like `["a","b"]`."""
    value = (value or "").strip()
    if value.startswith("["):
        data = json.loads(value)
        if not isinstance(data, list):
            raise ValueError("expected a JSON array")
        return [str(x) for x in data]
    return [x.strip() for x in value.split(",") if x.strip()]


def _text(value: str) -> str:
    return sys.stdin.read().rstrip("\n") if value == "-" else value


def add_orchestration_parser(sub) -> None:
    p = sub.add_parser("orchestration", aliases=["orch"], help="runs, tasks and supervised workers (experimental)")
    cmds = p.add_subparsers(dest="orch_cmd", required=True)
    common = argparse_parent()

    def add(name: str, help_: str):
        return cmds.add_parser(name, help=help_, parents=[common])

    c = add("run-create", "start a run")
    c.add_argument("--objective", required=True)
    add("run-list", "list runs")
    c = add("run-use", "make a run the default one")
    c.add_argument("--run", required=True)
    c = add("run-stop", "mark a run done or cancelled")
    c.add_argument("--run")
    c.add_argument("--status", choices=["done", "cancelled"], default="done")
    c = add("task-create", "add a task, optionally depending on other tasks")
    c.add_argument("--spec", default="")
    c.add_argument("--task-title", default="")
    c.add_argument("--deps", default="", help="task ids, comma separated or a JSON array")
    c.add_argument("--run")
    c = add("task-list", "list tasks")
    c.add_argument("--ready", action="store_true", help="only tasks that can start now")
    c.add_argument("--brief", action="store_true")
    c.add_argument("--run")
    c = add("task-update", "block a task, release a blocked one, or set its result")
    c.add_argument("--id", required=True)
    c.add_argument("--status", choices=["blocked", "ready"])
    c.add_argument("--result", help="JSON or text")
    c = add("worker-start", "start a worker for a ready task")
    c.add_argument("--task", required=True)
    c.add_argument("--worktree", choices=["current", "new-child", "new-top-level"], default="current")
    c.add_argument("--repo", default="", help="folder of the repo for a new worktree (default: the coordinator's)")
    c.add_argument("--base", default="")
    c.add_argument("--name", default="")
    c.add_argument("--agent", default="claude", help="claude or codex")
    c.add_argument("--model", default="")
    c.add_argument("--effort", default="")
    c.add_argument("--keep-open", action="store_true", help="keep the worker's pane open after it finishes")
    c.add_argument("--retry-of", default="", help="a settled dispatch of this task: lets a failed task be tried again")
    for name, help_ in (("worker-show", "a dispatch with its task and pane"), ("worker-read", "the text of a worker's pane"),
                        ("worker-stop", "stop a running worker"), ("worker-abandon", "fence a worker's assignment without killing it"),
                        ("worker-release", "clean up a settled worker (closes its pane)"),
                        ("worker-keep-open", "keep a worker's pane open after it finishes")):
        c = add(name, help_)
        c.add_argument("--dispatch", required=True)
        if name == "worker-read":
            c.add_argument("--limit", type=int, default=50, help="lines")
    c = add("send", "send mail (worker_done reports a worker's result)")
    c.add_argument("--to", default="", help="run:<id>, dispatch:<id> or a group: @all, @idle, @claude, @codex, @worktree:<folder> "
                   "(groups reach the other running workers of the run; a worker defaults to its coordinator)")
    c.add_argument("--type", choices=MESSAGE_TYPES, default="status", dest="mtype")
    c.add_argument("--subject", default="")
    c.add_argument("--body", default="", help="'-' reads it from stdin")
    c.add_argument("--task-id", default="")
    c.add_argument("--dispatch-id", default="")
    c.add_argument("--outcome", choices=["succeeded", "failed"])
    c.add_argument("--files-modified", default="")
    c.add_argument("--run")
    c = add("check", "read your inbox: the oldest unread message (default), --peek, or --all")
    c.add_argument("--run")
    c.add_argument("--dispatch")
    mode = c.add_mutually_exclusive_group()
    mode.add_argument("--peek", action="store_true", help="look without marking it handled")
    mode.add_argument("--all", action="store_true", help="the newest 100 messages, handled or not")
    c.add_argument("--ack", default="", help="mark a message id handled first")
    c.add_argument("--wait", action="store_true", help="wait until there is a message")
    c.add_argument("--timeout", type=float, default=600)
    c = add("ask", "ask your coordinator a question, then end your turn")
    c.add_argument("--question", required=True)
    c.add_argument("--options", default="", help="suggested answers, comma separated or a JSON array")
    c.add_argument("--wait", action="store_true", help="block until the answer arrives")
    c.add_argument("--timeout", type=float, default=600)
    c = add("answer", "answer a worker's question (the first answer is kept)")
    c.add_argument("--message", required=True, help="the question's message id")
    c.add_argument("--answer", required=True)
    c = add("deny", "decline the permission prompt a worker waits at, and tell it why (the user is asked first)")
    c.add_argument("--dispatch", required=True)
    c.add_argument("--reason", required=True, help="what the worker should do instead")
    c = add("gate-create", "block a task until a decision is recorded")
    c.add_argument("--task", required=True)
    c.add_argument("--question", required=True)
    c.add_argument("--options", default="", help="allowed answers, comma separated or a JSON array")
    c = add("gate-resolve", "record the decision of a gate (the first one is kept)")
    c.add_argument("--id", required=True)
    c.add_argument("--resolution", required=True)
    c = add("dispatch-show", "the dispatches of a task")
    c.add_argument("--task", required=True)
    c.add_argument("--preamble", action="store_true", help="also print what the worker was told")
    c = add("reset", "forget tasks, messages or everything (refused while a worker runs)")
    scope = c.add_mutually_exclusive_group(required=True)
    for s in ("tasks", "messages", "all"):
        scope.add_argument(f"--{s}", action="store_const", const=s, dest="scope")
    c.add_argument("--force", action="store_true")


def argparse_parent():
    import argparse

    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--json", action="store_true", help='print {"ok":true,"result":...} as one line')
    common.add_argument("--full", action="store_true", help="the complete record as pretty JSON")
    return common


def _out(args, result, formatter) -> int:
    if args.json:
        print(json.dumps({"ok": True, "result": result}))
    elif args.full:
        print(fmt.as_json(result))
    else:
        print(formatter(result))
    return 0


def _run(args, method: str, params: dict, formatter, timeout: float = 30) -> int:
    return _out(args, call(method, {k: v for k, v in params.items() if v not in (None, "")}, timeout=timeout), formatter)


def _simple(method: str, keys: dict, formatter):
    """A command that passes some of its arguments straight to one RPC. `keys`: argument name -> RPC parameter."""
    def cmd(args) -> int:
        return _run(args, method, {rpc: getattr(args, name, None) for name, rpc in keys.items()}, formatter)
    return cmd


def cmd_task_create(args) -> int:
    params = {"title": args.task_title, "spec": args.spec, "deps": parse_list(args.deps), "run": args.run}
    return _run(args, "orch.task_create", params, fmt.task_create)


def cmd_task_list(args) -> int:
    return _run(args, "orch.task_list", {"run": args.run, "ready": args.ready}, fmt.task_list_brief if args.brief else fmt.task_list)


def cmd_task_update(args) -> int:
    return _run(args, "orch.task_update", {"id": args.id, "status": args.status, "result": args.result}, fmt.done("task updated"))


def cmd_run_stop(args) -> int:
    run = args.run or call("orch.state", {})["current_run"]
    return _run(args, "orch.run_set_status", {"run": run, "status": args.status}, fmt.done(f"run {run} is {args.status}"))


def cmd_worker_start(args) -> int:
    params = {"task": args.task, "worktree": args.worktree, "repo": args.repo, "base": args.base, "name": args.name, "agent": args.agent,
              "model": args.model, "effort": args.effort, "keep_open": args.keep_open, "retry_of": args.retry_of}
    return _run(args, "orch.worker_start", params, fmt.worker_start, timeout=60)


def cmd_worker_stop(args, abandon: bool = False) -> int:
    word = "abandoned" if abandon else "stopped"
    return _run(args, "orch.worker_stop", {"dispatch": args.dispatch, "abandon": abandon}, lambda r: f"dispatch {args.dispatch} {word}; the task is {'retried' if r['outcome'] == 'retry' else r['outcome']}")


def cmd_send(args) -> int:
    params = {"to": args.to, "type": args.mtype, "subject": args.subject, "body": _text(args.body), "task_id": args.task_id,
              "dispatch_id": args.dispatch_id, "outcome": args.outcome, "files_modified": parse_list(args.files_modified), "run": args.run}
    done = "report sent: your task is settled; end your turn" if args.mtype == "worker_done" else "message sent"

    def text(result: dict) -> str:
        n = result.get("delivered")
        return done if n is None else f"sent to {n} worker{'' if n == 1 else 's'}" + ("" if n else " (no running worker matches that group)")

    return _run(args, "orch.send", {k: v for k, v in params.items() if v != []}, text)


def cmd_check(args) -> int:
    params = {"mode": "peek" if args.peek else "all" if args.all else "consume", "run": args.run, "dispatch": args.dispatch, "ack": args.ack}
    deadline = time.monotonic() + args.timeout
    while True:
        result = call("orch.check", {k: v for k, v in params.items() if v}, timeout=30)
        if result["messages"] or not args.wait or time.monotonic() >= deadline:
            return _out(args, result, fmt.check)
        time.sleep(POLL_SECONDS)


def cmd_ask(args) -> int:
    asked = call("orch.ask", {"question": args.question, "options": parse_list(args.options)})
    if not args.wait:
        return _out(args, asked, fmt.ask)
    deadline = time.monotonic() + args.timeout
    while time.monotonic() < deadline:
        for m in call("orch.check", {"mode": "consume"})["messages"]:
            if m["kind"] == "answer":
                return _out(args, m, lambda x: x["body"])
            print(fmt.message(m))  # other mail is shown, not lost
        time.sleep(POLL_SECONDS)
    print("No answer yet (still pending).", file=sys.stderr)
    return 2


def cmd_reset(args) -> int:
    return _run(args, "orch.reset", {"scope": args.scope, "force": args.force}, fmt.done(f"reset {args.scope}"))


HANDLERS = {
    "run-create": _simple("orch.run_create", {"objective": "objective"}, fmt.run_create),
    "run-list": _simple("orch.state", {}, fmt.run_list),
    "run-use": _simple("orch.run_use", {"run": "run"}, fmt.done("current run changed")),
    "run-stop": cmd_run_stop,
    "task-create": cmd_task_create, "task-list": cmd_task_list, "task-update": cmd_task_update,
    "worker-start": cmd_worker_start,
    "worker-show": _simple("orch.worker_show", {"dispatch": "dispatch"}, fmt.worker_show),
    "worker-read": lambda a: _run(a, "orch.worker_read", {"dispatch": a.dispatch, "lines": a.limit}, lambda r: r["text"]),
    "worker-stop": cmd_worker_stop, "worker-abandon": lambda a: cmd_worker_stop(a, abandon=True),
    "worker-release": _simple("orch.worker_release", {"dispatch": "dispatch"}, fmt.done("worker released")),
    "worker-keep-open": _simple("orch.worker_keep_open", {"dispatch": "dispatch"}, fmt.done("the worker's pane stays open")),
    "send": cmd_send, "check": cmd_check, "ask": cmd_ask,
    "deny": _simple("orch.deny", {"dispatch": "dispatch", "reason": "reason"}, fmt.done("denied: Esc was pressed at the prompt and the worker got your reason as mail")),
    "answer": _simple("orch.answer", {"message": "message", "answer": "answer"}, fmt.done("answered")),
    "gate-create": lambda a: _run(a, "orch.gate_create", {"task": a.task, "question": a.question, "options": parse_list(a.options)},
                                  lambda r: f"gate {r['gate']} created; the task is blocked until: dr orchestration gate-resolve --id {r['gate']} --resolution <answer>"),
    "gate-resolve": _simple("orch.gate_resolve", {"id": "id", "resolution": "resolution"}, fmt.done("gate resolved")),
    "dispatch-show": lambda a: _run(a, "orch.dispatch_show", {"task": a.task, "preamble": a.preamble}, fmt.dispatch_show),
    "reset": cmd_reset,
}


def cmd_orchestration(args) -> int:
    return HANDLERS[args.orch_cmd](args)


COMMANDS = {"orchestration": cmd_orchestration, "orch": cmd_orchestration}
