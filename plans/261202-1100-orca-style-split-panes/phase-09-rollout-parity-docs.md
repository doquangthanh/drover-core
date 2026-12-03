# Phase 9 - Rollout, parity, docs

## Context Links
- `design/features.json` + `design/check-parity.mjs` (herd), `docs/system-architecture.md`, `docs/project-changelog.md`,
  `docs/development-roadmap.md`, drover-desktop What's New view (`views/whats_new.rs`)

## Overview
Priority P2. Status: partly done 2026-12-02 (parity rows + changelog written; flag NOT turned on; What's New, roadmap and manual compat list NOT done; parity check NOT run: node not on PATH). Turn the flag on by default after phases 4-8 are used for a while.

## Key Insights
- Verified: `features.json` requires a row per user-visible feature with web/native status; check script fails otherwise.
- Web UI is out of scope: its row is `planned` (it still works on the old shape: tabs + inner layouts).

## Requirements
- Rows: "Tab groups + split by drag", "Diff/file tabs in splits", "Quick open in empty pane", "Tab chords",
  "Browser tab" (native: done with note "handoff card" if option A).
- `[ui] tab_groups` default true; setting stays to turn it off.
- Docs: architecture section "Space layouts" (from phase 3) final; changelog; roadmap; desktop What's New entry.
- Compat check list run by hand: TUI on a space with doc tabs; web UI on same; older GPUI; Python fallback daemon
  start/stop keeps layouts.

## Architecture
No new code beyond flag default and data rows.

## Related Code Files
- Modify: `design/features.json`, `docs/*.md` (herd); `ui_config.rs` default, `views/whats_new.rs` (desktop)

## Implementation Steps
1. Parity rows; run `node design/check-parity.mjs` (light).
2. Flag default flip + test of default.
3. Docs + What's New.
4. Manual compat list (record results; anything not run is marked "not run").

## Todo List
- [x] parity rows (check script not run)
- [ ] flag default on
- [x] docs: changelog + roadmap row (desktop has no What's New screen, only its changelog)
- [ ] manual compat list (nobody has run these yet; core v0.2.28 + desktop PR #49 released):
  - [ ] TUI (`dr tui`) against the new daemon: tabs and splits look as before
  - [ ] web UI against the new daemon: snapshot has `space_layouts`, UI ignores it
  - [ ] older GPUI (v0.2.26) against the new daemon: tabs still show
  - [ ] Python fallback daemon: save keeps `space_layouts`, a Rust daemon reads it back
  - [ ] new desktop with `tab_groups = true`: drag, split, close, restart restores the tree
  - [ ] new desktop against the Python daemon: `layout.*` fails with a toast, view stays usable

## Success Criteria
- Parity check passes; compat list done with results written in the PR.

## Risk Assessment
- Users with custom keymaps: new chords may clash; What's New mentions remap.

## Security Considerations
- None new.

## Next Steps
Follow-ups: PR tab kind, web UI parity (drover-web plan), browser webview if spike says go.
