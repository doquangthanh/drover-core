# Phase 1 - Engine: model, state machine, store

Priority: high. Status: done (engine, mail, gates, store + 19 tests; not wired into Ctx yet). Repo: `herd`, `rust/crates/drover-daemon`.

## Context (read from code)
- `persistence.rs` (session.json shared with the Python daemon; do not touch its format), `state_store.rs` (state dir files),
  `event_hub.rs` (events to UIs), `messages_log.rs` (OrchestrationPolicy), `manager_panes.rs` (`NewPane.parent`).

## Requirements
- Pure, I/O-free **engine** (`orchestration/engine.rs`) holding Runs, Tasks, Dispatches, Messages, Gates and the rules:
  - task readiness from deps; cycle check on `task-create`; `blocked` by gate or `task-update`.
  - dispatch lifecycle: `active -> succeeded|failed|stopped|abandoned`; only the active dispatch id may settle its task;
    a stale id is refused (`stale_dispatch`).
  - circuit breaker: 3 failed attempts -> task `failed`.
  - mail: FIFO inbox per run and per dispatch; `check` returns the oldest unread and marks it handled; `peek/all` do not.
  - gates: first resolution kept; same again OK; different -> `answer_conflict`.
- Store: `orchestration.json` in the state dir (atomic write, tolerant load), loaded at start, saved on change (debounced).
- Events: `orchestration` in the combined state (runs, tasks, dispatches, unread counts), cheap to diff.
- All ids opaque short ids (`run_`, `task_`, `disp_`, `msg_`, `gate_`).

## Files
- Create: `src/orchestration/{mod,model,engine,store,ids}.rs` with `#[cfg(test)]` modules
- Modify: `src/lib.rs`, `Cargo.toml` (direct `serde` dependency). `ctx.rs` wiring moved to phase 2 (nothing uses the engine before the RPCs exist)
- Docs: `docs/system-architecture.md`, `docs/project-changelog.md`

## Steps
1. Model structs + serde (unknown fields tolerated).
2. Engine rules with table-driven tests (DAG diamond, cycle, breaker, stale dispatch, gate conflict, mail order).
3. Store + round-trip test + corrupt-file test (starts empty, keeps a `.bak`).
4. Event snapshot builder + test.

## Todo
- [x] model + serde
- [x] engine + tests
- [x] store + tests
- [x] event snapshot
- [x] docs

## Success
- `cargo test -p drover-daemon` (capped, scratch copy because of the stray `rust/crates/drover-desktop/` folder) passes.

## Risks
- State growth: cap messages per run (e.g. 1000) and archive old runs; documented.
