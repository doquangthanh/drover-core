# Phase 4 - Web view

Priority: high. Status: done (web view checked in Chrome against a scratch daemon); native is phase 5. Repo: `drover-web/frontend`. Needs phase 2.

## Requirements (mockup to be redone for this model: Tasks table instead of repo members)
- Nav **Runs** (next to Agent tree): list of runs with roll-up (working / needs you / done / failed).
- Run detail: objective, coordinator row, **Tasks table** (title, deps, status, worker + worktree, last report), a small
  DAG, the **mail feed** (worker_done, questions, escalations) and **gates** with Resolve buttons.
- Actions: nudge coordinator, resolve gate, answer a question, open a worker pane / diff, stop / release / retry a worker,
  stop all, reset a run (confirm).
- Phone layout; Settings -> Experimental toggle.

## Files
- Create: `src/orchestration/*` (view, list, detail, task-table, mail-feed, gate-card, store, logic + tests)
- Modify: view registry, nav, `core/protocol-types.ts`, settings

## Todo
- [x] types + logic + vitest
- [x] list + detail + tasks table + DAG
- [x] mail feed + gates + actions
- [x] settings toggle (a Turn on button in the view), phone layout (CSS only, not looked at)
- [x] tsc + specs + real check in Chrome against a scratch daemon

## Success
- Watch the phase-2 scratch run live in the browser. Not run yet.

## As built / differences
- Files: `drover-web/frontend/src/orchestration/*` (types, logic + tests, store, actions, view, list, detail, task table, graph, mail feed, task panel, new-run dialog, tab button), `styles/orchestration.css`; nav in the top bar (`Runs` with a needs-you count), mobile More menu and the palette.
- The task detail is an overlay drawer, not a column (a side column squeezed the main area at 1100 px).
- Daemon addition: `orch.run_start` (run + coordinator pane in one step); the coordinator's first prompt comes from `preamble::coordinator_prompt`.
- No `Deny with reason` button yet (phase 6). The settings toggle is a button in the view, not a section in Settings (Settings only edits whole files).
- Checked live: turn on, New run, coordinator started, tasks/workers/gate/question driven by the CLI, answer a question, resolve a gate, task panel, state kept after a reload. Not checked: a worker at a real permission prompt (unit-tested only), phone layout, Stop all, Retry, Release, Keep open buttons.
