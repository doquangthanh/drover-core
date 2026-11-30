"""Short, readable output for `dr orchestration`: the ids and state the next command needs, the next step last."""

from __future__ import annotations

import json


def _counts(counts: dict) -> str:
    return ", ".join(f"{n} {s}" for s, n in sorted(counts.items())) or "no tasks"


def run_create(r: dict) -> str:
    return (f"run {r['run']} created (it is now the current run)\n"
            'next: dr orchestration task-create --spec "<work>" [--task-title "<title>"] [--deps <task ids>]')


def run_list(r: dict) -> str:
    runs = r.get("runs", [])
    if not runs:
        return "No runs.\nnext: dr orchestration run-create --objective \"<goal>\""
    cur = r.get("current_run")
    return "\n".join(f"{'*' if x['id'] == cur else ' '} {x['id']} {x['status']} ({_counts(x.get('counts', {}))}, {x.get('unread', 0)} unread) {x['objective']}" for x in runs)


def task_create(r: dict) -> str:
    return f"task {r['task']} created\nnext: dr orchestration worker-start --task {r['task']} --worktree current --agent claude"


def task_list(r: dict) -> str:
    tasks = r.get("tasks", [])
    if not tasks:
        return f"No tasks in {r.get('run', 'the run')}."
    lines = [f"{t['id']} {t['status']:<10} {('deps ' + ','.join(t['deps'])) if t['deps'] else 'no deps':<24} {t['title']}" for t in tasks]
    ready = [t["id"] for t in tasks if t["status"] == "ready"]
    if ready:
        lines.append("next: worker-start for the ready tasks: " + ", ".join(ready))
    return "\n".join(lines)


def task_list_brief(r: dict) -> str:
    return "\n".join(f"{t['id']} {t['status']} {t['title']}" for t in r.get("tasks", [])) or "No tasks."


def worker_start(r: dict) -> str:
    pane = r.get("pane") or {}
    return (f"dispatch {r['dispatch']} started for {r['task']} in pane {pane.get('name', '?')} ({r['cwd']})\n"
            f"next: end your turn; you are woken when a worker reports, asks or stops (or: dr orchestration check --run {r['run']})")


def worker_show(r: dict) -> str:
    d, t, pane = r["dispatch"], r["task"], r.get("pane")
    where = f"pane {pane['name']} ({pane['state']})" if pane else "no pane"
    return (f"dispatch {d['id']} {d['status']} attempt {d['attempt']} of task {t['id']} ({t['status']}): {t['title']}\n"
            f"agent {d['agent']}{' model ' + d['model'] if d.get('model') else ''}, {where}, worktree {d.get('worktree') or '-'}")


def dispatch_show(r: dict) -> str:
    t = r["task"]
    lines = [f"task {t['id']} {t['status']}: {t['title']} (attempts {t['attempts']})"]
    lines += [f"  attempt {d['attempt']}: {d['id']} {d['status']} ({d['agent']})" for d in r.get("dispatches", [])]
    if r.get("preamble"):
        lines += ["--- preamble ---", r["preamble"].rstrip()]
    return "\n".join(lines)


def message(m: dict) -> str:
    head = f"[{m['kind']}] {m.get('subject') or ''}".rstrip()
    ids = ", ".join(x for x in (m.get("task_id"), m.get("dispatch_id")) if x)
    out = [f"{head} ({ids})" if ids else head]
    if m.get("outcome"):
        out.append(f"outcome: {m['outcome']}")
    if m.get("body"):
        out.append(m["body"].rstrip())
    if m.get("files"):
        out.append("files: " + ", ".join(m["files"]))
    if m.get("options"):
        out.append("options: " + ", ".join(m["options"]))
    if m["kind"] == "question":
        out.append(f"answer with: dr orchestration answer --message {m['id']} --answer \"<answer>\"")
    return "\n".join(out)


def check(r: dict) -> str:
    msgs = r.get("messages", [])
    if not msgs:
        return "No messages."
    return "\n\n".join(message(m) for m in msgs) + f"\n\nunread: {r.get('unread', 0)}" + (
        "\nnext: run check again until it prints No messages." if r.get("unread") else "")


def ask(r: dict) -> str:
    return f"question {r['message']} sent (pending)\nnext: end your turn; the answer arrives as mail and you are woken (or: dr orchestration ask ... --wait)"


def done(text: str):
    return lambda _r: text


def state(r: dict) -> str:
    return run_list(r)


def as_json(r: object) -> str:
    return json.dumps(r, indent=2)
