---
title: "Orca-style split panes (tab groups, any tab kind in any split)"
description: "Per-space pane tree whose leaves are tab groups holding terminal, diff, file and browser tabs; daemon model + RPC, GPUI client."
status: pending
priority: P2
effort: 46h
branch: docs/changelog-0.2.27
tags: [layout, daemon, rpc, gpui, desktop, orca]
created: 2026-12-02
---

# Orca-style split panes

Goal: Orca's model (https://orca.dev/docs/model/tabs-panes-splits). Each space (= worktree folder) owns ONE outer
pane tree; each leaf is a **tab group**; a group tab is a terminal (an existing Drover tab, with its own inner
splits), a diff, a file, or a browser. Drag tabs between groups or to a right/bottom edge to split.

## Core idea (keeps every old client working)
```
space s1 ──> space_layouts["s1"] (NEW, outer tree)        tabs (UNCHANGED)
   split row 0.6                                           t3: layout = inner pane tree (%4 | %5)
   ├─ group g7 [t3*, d9]   d9 = diff doc (items map)       t8: layout = %9
   └─ group g8 [t8*, d10]  d10 = browser doc
```
- Existing `Tab` + `layout_tree` = Orca's "terminal tab with internal splits". Not changed.
- New top-level `space_layouts` key in snapshot and session.json. Old TUI / web / older GPUI ignore it (verified for
  proto `Snapshot` and Python TUI; web assumed). Migration = lazy: no entry -> one group with all tabs of the space.
- One pure `reconcile()` (drover-core) fixes the outer tree after ANY change (tab created/closed by TUI, web, CLI).

## Repos and order
herd phases 1-3 -> core tag (v0.2.28) -> drover-desktop phases 4-9 bump the git tag. Web UI (drover-web): out of scope.

## Phases
> 2026-12-03: GPUI is being replaced by Electron (plan `261203-1648-electron-shell-in-drover-desktop`). The client
> work of phases 4-9 moves to that plan's phase 6 (React). Rows below record the GPUI state only.

| # | Phase | Repo | Effort | Status |
|---|-------|------|--------|--------|
| 1 | [Core group tree model + reconcile](phase-01-core-group-tree-model.md) | herd | 5h | done |
| 2 | [Daemon state, persistence, compat](phase-02-daemon-state-persistence-compat.md) | herd | 4h | done |
| 3 | [layout.* RPC + proto client](phase-03-layout-rpc-and-proto.md) | herd | 5h | done (v0.2.28 released) |
| 4 | [GPUI groups render + dividers](phase-04-gpui-group-render-and-dividers.md) | desktop | 8h | todo |
| 5 | [GPUI tab drag-drop + edge split](phase-05-gpui-tab-drag-drop-edge-split.md) | desktop | 8h | todo |
| 6 | [Diff + file tabs](phase-06-diff-and-file-tabs.md) | desktop | 5h | todo |
| 7 | [Quick open, hover card, chords](phase-07-quick-open-hover-card-shortcuts.md) | desktop | 6h | code done (not run in GUI) |
| 8 | [Browser tab](phase-08-browser-tab.md) | desktop (+herd) | 3h (+6h spike) | option A done; spike B dropped |
| 9 | [Rollout, parity, docs](phase-09-rollout-parity-docs.md) | both | 2h | partly (flag still off) |

Each phase ships alone: 1-3 change nothing visible; 4-8 sit behind `[ui] tab_groups` (default off) until 9.

## Key decisions (proposed)
- Outer tree is daemon-owned (synced across windows, saved per space). MRU, hover, drag preview: client-only.
- Drop zones: right edge, bottom edge, center (= move into group). Like Orca. Left/top: open question.
- Doc tabs are inline `items` (kind + props), not `Tab` entities: old clients never see them.
- Session `version` stays 1 (additive key); the layout entry carries its own `"v": 1`.
- Python daemon: passthrough only (keeps `space_layouts` on save). New RPCs are Rust-daemon only.
- Editor = read-only file view (reuse `text_view`); editing stays in the Files view. PR tab: later (kind reserved).

## Verified vs assumed
Verified (read): layout_tree.rs/.py shapes, `tab.set_layout` check, persistence.rs + session_persistence.py, proto
`Snapshot` (serde default, no deny_unknown), desktop layout_view.rs/drag.rs/topbar.rs, `diff_view`/`text_view`
renderers, `chat.files` file ranking, keymap next/prev_tab, desktop pinned to core tag v0.2.26.
Assumed: web UI ignores unknown snapshot keys; space == worktree for users; wry child-webview limits (phase 8).

## Big risk: browser tab in GPUI
GPUI 0.2.2 has no webview. Options in phase 8. Recommended: ship handoff card first, time-boxed wry spike second.

## Open questions
1. Browser: DECIDED 2026-12-02 = handoff card (A) only, no wry spike.
2. Keep the top tab strip when the flag is on, or remove it (Orca has none)? Plan: remove, group bars replace it.
3. Left/top drop zones too, or Orca's right/bottom only?
4. Should Python daemon get the layout.* RPCs (parity) or stay passthrough? Plan: passthrough.
5. PR tab kind: in this plan or later? Plan: later.
