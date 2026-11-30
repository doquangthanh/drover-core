---
title: Orchestration like Orca - Runs, Tasks, Dispatches, mail, gates (Rust daemon, web + native)
status: planned
created: 2026-11-30
supersedes: ../261130-1013-missions-orchestrator/
---

# Orchestration like Orca

Goal: the same structured multi-agent layer as Orca's "Orchestrate": a coordinator agent makes a **Run**, splits it
into **Tasks** (with dependencies), starts supervised **workers** (one **Dispatch** each, own worktree), gets their
results as **mail**, and the user watches it all in one view. Source studied: Orca `docs/.../cli/orchestration.mdx`
and `skill-guides/orchestration/` (docs only; Orca's code and UI were not read).

## Decisions (user)
- Orca's model, not Missions. Rust daemon first (the one that runs). Web and native together.

## Model (Orca terms kept so people and agents who know Orca feel at home)
- **Run**: durable namespace + coordinator inbox. Never schedules or places workers.
- **Task**: `title`, `spec`, `deps[]`, status `pending|ready|dispatched|completed|failed|blocked`, result, attempts.
  `ready` = every dependency `completed`. Circuit breaker: 3 failed attempts -> `failed`.
- **Dispatch**: one attempt of a task on a pane (worktree, agent, optional model/effort). Authority for `worker_done`.
- **Message** (mail): `status|dispatch|worker_done|escalation|question|answer|heartbeat`, to `run:<id>`, `dispatch:<id>`
  or a group (`@all|@idle|@claude|@codex`), FIFO per inbox; `check` consumes one, `--peek/--all` do not.
- **Gate**: coordinator-owned question that blocks a task; first resolution wins.

## Behaviour that makes it work
- Coordinator starts workers, then ends its turn; the daemon **wakes** it (one line typed into its prompt, same mechanism
  as today's `<dr from=...>`) when a worker reports, asks, escalates or stops.
- Worker gets a **preamble** with task and dispatch ids and the contract: report `worker_done` exactly once (even on
  failure) with `--outcome`; ask via `ask`, not local prompts.
- Worker exits without a report -> dispatch fails, task back to `ready` (or `failed` at the breaker), coordinator mailed.
- Permission prompt on a worker (`blocked`) -> `escalation` mail naming the prompt; only the user may allow it, the
  coordinator may `deny` with a reason; coordinator `approve` only if the user turns that setting on (default off).
- Lifecycle: settled / ended / destroyed; `worker-release`, `worker-keep-open`, `worker-stop`, `worker-abandon`, retry.

## Phases
| # | Phase | Where | Status |
|---|-------|-------|--------|
| 1 | [Engine: model + state machine + store](phase-01-engine-and-store.md) | herd Rust | done |
| 2 | [RPC, worker start, mail, wake, escalation](phase-02-rpc-workers-mail.md) | herd Rust | done (deny/approve later) |
| 3 | [CLI `dr orchestration` + skill text](phase-03-cli-and-skill.md) | herd Python CLI | done |
| 4 | [Web view](phase-04-web-view.md) | drover-web | done |
| 5 | [Native view](phase-05-native-view.md) | drover-desktop | code done, check by eye pending |
| 6 | [Remote workers, approve/deny, Python daemon](phase-06-remote-and-parity.md) | all | groups and deny done; remote, approve, Python, TUI not built (see the phase) |

Order: 1 -> 2 -> 3, then 4 and 5 in parallel, then 6.

## Defaults I picked (change them if you disagree)
- Behind **Settings -> Experimental -> Orchestration** (default off), like Orca.
- CLI name `dr orchestration` (alias `dr orch`); command names mirror Orca's (`run-create`, `task-create`, `worker-start`...).
- Tasks live in a Run; several Runs allowed, commands default to the newest.
- Reuses today's `dr run/wait/send`, `parent`, OrchestrationPolicy (max_panes, max_depth), worktrees, status monitor.

## Out of scope for v1
Bots (Slack/Linear/GitHub triggers), cloud VM per worktree, per-provider model catalogs beyond passing `--model/--effort`
through, mobile push.

## Open questions
1. Experimental toggle default off: OK?
2. Keep the old `dr run/wait` flow untouched (yes, assumed): runs without a Run stay as they are.
