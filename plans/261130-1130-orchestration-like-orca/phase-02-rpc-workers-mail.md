# Phase 2 - RPC, worker start, mail, wake, escalation

Priority: high. Status: done except `deny`/`approve` (moved to phase 6); real run on a scratch daemon passed. Repo: `herd`, `rust/crates/drover-daemon`. Needs phase 1.

## Context
- `methods/*.rs` (method table in `methods/mod.rs`), `manager_panes.rs` (spawn, env, parent), `status_monitor.rs`
  (detects `blocked`), `parent_notes.rs` + `methods/wait_children.rs` (lines typed into a parent), `methods/files_git.rs`
  and `git.rs` (`create_worktree`, `remove_worktree`).

## Requirements
- RPC (names follow Orca): `orch.run_create`, `run_list`, `run_use`, `task_create`, `task_list {ready?}`, `task_update`,
  `worker_start {task, worktree: current|new-child|new-top-level, repo?, name?, agent, model?, effort?, keep_open?, retry_of?}`,
  `worker_show`, `worker_read`, `worker_stop`, `worker_release`, `worker_keep_open`, `worker_abandon`,
  `send {to, type, subject, body, task_id?, dispatch_id?, outcome?, files_modified?}`, `check {run, peek?, all?, wait?, ack?}`,
  `ask {question, options?, wait?}`, `gate_create`, `gate_resolve`, `dispatch_show {task, preamble?}`, `reset {tasks|messages|all}`.
- `worker_start`: create the worktree (new-child/new-top-level) or use the coordinator's, spawn the agent pane with
  `parent = coordinator`, env `DR_ORCH_RUN/TASK/DISPATCH`, and **prepend the worker preamble** (ids + contract) to the prompt.
- Wake: when mail for a coordinator arrives and its pane is idle, type one line (`<dr wake run=... check="dr orchestration check --run ID">`)
  using the existing parent-note mechanism; never while the pane is `working`.
- Exit handling: a worker pane that exits without `worker_done` fails its dispatch; task returns to `ready` (breaker applies);
  coordinator gets a `status` mail.
- Escalation: when a worker pane becomes `blocked`, send an `escalation` mail naming the prompt.
- `deny {dispatch, prompt, reason}`; `approve` exists but is refused unless the setting is on (phase 6 wires the setting).
- Respect max_panes / max_depth; every refusal is a clear error with `data.kind`.

## Files
- Create: `src/methods/orchestration.rs` (+ submodules if over 200 lines), `src/orchestration/{worker,wake,preamble}.rs`
- Modify: `src/methods/mod.rs`, `src/manager_panes.rs` (env), `src/status_monitor.rs` hook, `src/methods/panes.rs` (exit hook)

## Todo
- [x] run/task/gate RPCs
- [x] worker_start + preamble + env + worktree
- [x] mail send/check/ask + wake
- [x] exit handling + breaker
- [x] escalation (`deny` moved to phase 6)
- [x] lifecycle (stop/release/keep-open/abandon)
- [x] real run on a scratch daemon with a fake agent that follows the contract

## Success
- Tests per module; a scratch end-to-end: a Run with a 3-task DAG (a, b, c depends on a and b) finishes with 2 fake workers
  in parallel, then the third; a worker that exits silently is retried once. Not run yet.

## Risks / security
- Mail bodies are agent text: shown as text, size-capped, never executed.
- Waking must not type into a pane the user is using: only when idle, and never with Enter if the pane is not an agent.
- `reset` is destructive: refuse while a coordinator has live dispatches unless `--force`.

## As built / differences
- `deny` and `approve` are not in this phase: answering a permission prompt means agent-specific keystrokes, and the existing
  `agents_may_answer_permission_prompts` policy gate (`gate_agent_input`) already sits on that path. Phase 6 decides how to reuse it.
- Workers: `claude` or `codex` (they take the first prompt as an argument). `effort` is stored but not applied. `model` is passed as `--model`.
- `worker_read` needs the pane: after `worker_release` the pane is gone, so its output is gone too (no archive yet).
- `ask --wait` is not in the RPC: the CLI (phase 3) polls `check`.
- Mail waits in the inbox; the wake line is typed only into an idle agent (not blocked, not mid-`dr wait`, nothing half-typed).
