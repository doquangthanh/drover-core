# Phase 3 - Web Missions view

Priority: high. Status: todo. Repo: `drover-web/frontend`. Needs phase 1 (phase 2 helps for real runs).

## Context
- Views are registered in `views/register.ts` / `view-registry.ts`; Agent tree (`views/agent-tree-*.tsx`) and Flow board
  (`views/agent-flow-board.tsx`) already show parent/child agents. Send-to-agent helpers: `changes/send-to-agent-text.ts`.

## Requirements
- Nav entry **Missions** next to Agent tree. Left: missions with a roll-up glyph (working / needs you / review / done).
- Create dialog: goal, repos (pick from spaces or the folder picker), coordinator agent, Start.
- Detail: goal, coordinator row, members table (repo, branch, state, changes +/-, report outcome + summary, open pane,
  open diff in Changes), MISSION.md preview, Flow board filtered to the mission's panes.
- Actions: nudge the coordinator (prompt), set review/done, stop all, close (confirm; clean worktrees only).
- Phone layout: list then detail screen.

## Files
- Create: `src/missions/{missions-view,mission-list,mission-detail,create-dialog,missions-store,missions-logic}.tsx|ts` + tests
- Modify: view registry, nav, `core/protocol-types.ts` (Mission types), styles

## Todo
- [ ] types + logic + vitest (roll-up, formatting)
- [ ] list + detail + create dialog
- [ ] actions + confirm dialogs
- [ ] phone layout
- [ ] tsc + specs + real check in Chrome against a scratch daemon

## Success
- Create a mission in the UI over two temp repos, watch members change state, see the reports. (Not run yet.)

## Risks
- Large MISSION.md: preview capped and rendered as text.
