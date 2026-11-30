---
title: Missions - orchestrate a goal across agents and repos (Orca-style Orchestrate for Drover)
status: superseded by ../261130-1130-orchestration-like-orca/ (the user asked for the Orca model)
created: 2026-11-30
---

# Missions

Goal: hand one big task to a coordinator agent that splits it, starts worker agents in their own git worktrees,
and gets their results back, with one screen to watch it all. Base: `../261116-1130-multi-repo-mission-orchestrator/design.md`
(draft from 2026-11-16, written for the Python daemon; this plan adapts it). Idea source: Orca "Orchestrate".

## Decisions already made (by the user)
- Follow the Missions design (mission = goal + coordinator + one member per repo), not Orca's Task/DAG model.
- Daemon: **Rust only** first (`rust/crates/drover-daemon`, the daemon that really runs). Python fallback later.
- UI: **web and native together**.

## Defaults I picked for the open questions (change them if you disagree)
- Q1 members are always git worktrees (branch `dr/<mission-slug>`), isolation first.
- Q2 the daemon creates worktrees and registers members at create time; the **coordinator starts each worker** with
  `dr mission start <member> "<prompt>"` (like Orca's `worker-start`): the daemon spawns the pane in the member's
  worktree with `parent = coordinator`. Predictable placement, flexible prompts.
- Q3 coordinator runs in a scratch folder `<state>/missions/<id>/` (clean, cannot edit repos by accident).
- Q4 CLI + daemon + web + native in this plan, in the order of the phases.

## Added from Orca (small, high value)
- Structured worker report: `dr mission report --outcome succeeded|failed --summary "..." [--files ...]`
  (Orca's `worker_done`). Stored on the member, shown in the UI, and a one-line note is typed into the coordinator.
- `needs you` roll-up: a mission is "needs you" when the coordinator or any member is blocked on a prompt.

## Phases
| # | Phase | Where | Status |
|---|-------|-------|--------|
| 1 | [Daemon core (Rust)](phase-01-rust-daemon-core.md) | herd `rust/crates/drover-daemon` | todo |
| 2 | [CLI `dr mission` + skill + brief](phase-02-cli-skill-brief.md) | herd `src/drover/cli`, `skill/` | todo |
| 3 | [Web Missions view](phase-03-web-missions-view.md) | drover-web | todo |
| 4 | [Native Missions view](phase-04-native-missions-view.md) | drover-desktop | todo |
| 5 | [Polish: notifications, cleanup, remote, TUI](phase-05-polish.md) | all | todo |

Order: 1 -> 2 -> (3 and 4 can go in parallel once 1 is done) -> 5.

## Out of scope (v1)
Task DAG / scheduler, decision gates, group messages (`@all`), auto PR / merge, per-worker model flags, mission
templates, sharing between users, Python daemon support.

## Risks (details in phases)
Coordinator quality depends on the brief; resume re-pointing by (space, name); worktree sprawl; runaway cost
(limits + "stop all"); session.json is shared with the Python daemon (new `missions` key must be ignored by it).

## Open questions for you
1. Max members per mission default 5: right?
2. Should "Start" in the UI also ask which agent the workers use (claude/codex), or always claude?
