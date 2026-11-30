# Phase 5 - Polish

Priority: medium. Status: todo. Repos: all. Needs phases 1-4.

## Requirements
- Notification + Inbox card per mission when it needs you (a member or the coordinator is blocked on a prompt).
- Close/cleanup flow with a clear list of what will be removed and what is kept (dirty worktrees).
- Remote machines as members (the daemon already forwards RPC by `machine`); decide how a member picks its machine.
- TUI: a Missions group in the sidebar (no new pane rendering).
- Python daemon parity (only if still wanted): same RPCs, `missions.json` shared.
- Optional, only if asked: decision gates, `@all` messages, a minimal task list with dependencies (Orca's DAG).

## Todo
- [ ] needs-you notification and Inbox card
- [ ] cleanup flow
- [ ] remote member design + test
- [ ] TUI group
- [ ] Python daemon port (decide first)

## Success
- Each item has a test and a real run; the roadmap and changelog are updated.
