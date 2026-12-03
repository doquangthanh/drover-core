# Phase 4 - GPUI: render the group tree, group tab bars, dividers (drover-desktop)

## Context Links
- `drover-desktop/rust/crates/drover-desktop-native/src/layout_view.rs` (`tab_body`, `node_view`, `pane_frame`)
- `drag.rs` (`Drag::Split`, `split_bounds`, `save_ratio`), `topbar.rs` (`tab_bar`), `workspace_app.rs`
  (`app.tab`, `attach_visible`, `select_tab`, `keep_selection_valid`), `ui_config.rs`, `Cargo.toml` (core tag)

## Overview
Priority P1. Status: code done 2026-12-02 (compiles, unit tests pass); NOT visually checked, tag bump pending (v0.2.28 not released). Behind `[ui] tab_groups = false` (default). Terminals only (doc tabs show a stub card).

## Key Insights
- Verified: ratios are relative (`flex_basis(relative(ratio))`) and saved in the daemon -> window resize does not move
  boundaries; Orca's "pinned boundaries" holds for free. Per-space tree = per-worktree layout.
- Verified: `attach_visible` attaches only `app.tab`'s panes. With groups, every group's ACTIVE terminal tab is on
  screen -> attach all of them.
- `app.tab` is used in ~22 places (grep). Keep it, meaning "active tab of the focused group" -> few edits.
- `workspace_app.rs` is 572 lines: add new modules, do not grow it.

## Requirements
- Render `store.space_layout(space)`: split -> two sides + divider; group -> header bar + active tab body.
- Group bar: tabs (icon, name, state mark, close on hover/active), "+" (new terminal tab into this group), split
  button (split right empty), 2 px accent bar on top of the FOCUSED group (Orca colour bar).
- Terminal tab body = existing `node_view` of that tab's inner layout (unchanged, incl. inner split buttons).
- Outer divider drag: draw live, save once on release via `layout.set_ratio`; double-click = 0.5.
- Clicking in a group focuses it (`layout.focus`) and sets `app.tab`.
- Flag off -> exact current UI. Flag on -> top tab strip hidden (keep "N put away" chip; settled tabs hidden in groups).

## Architecture
```
tab_body ─ flag? ─ no ─> node_view(app.tab)          (today)
               └ yes ─> group_view::tree(layout.root)
                          ├ split  -> flex + divider (Drag::Split{scope: Outer{space}})
                          └ group  -> group_bar + body(active)
                                        terminal: node_view(tab.layout)  | doc: doc_view stub (phase 6/8)
```
- Generalise `Drag::Split` with `scope: Inner{tab} | Outer{space}`; key in `split_bounds` = `"{scope}|{path}"`.
  `save_ratio` dispatches: inner -> `tab.set_layout` (today), outer -> `layout.set_ratio`.

## Related Code Files
- Modify: `Cargo.toml` (drover-core/proto tag v0.2.28)
- Create: `src/group_view.rs` (tree + divider), `src/group_bar.rs` (tab bar of a group)
- Modify: `layout_view.rs` (`tab_body` branch), `drag.rs` (scope), `workspace_app.rs` (`attach_visible` over all
  active terminal tabs; focus sync), `topbar.rs` (hide strip when flag on), `ui_config.rs` (flag)

## Implementation Steps
1. Bump tag; fix compile only where `Snapshot` grew (none expected: new field).
2. Flag in `ui_config.rs` + settings toggle line ("Tab groups (preview)").
3. `group_view.rs`: recursive render; reuse gutter code from `node_view` (move the gutter builder into a shared fn
   used by both -> DRY).
4. `group_bar.rs`: tab chip builder; reuse chip code from `topbar.rs` (extract `tab_chip(...)` used by both).
5. `attach_visible`: collect pane ids of every group's active terminal tab.
6. Focus: click group -> `layout.focus` RPC + `select_tab`; RPC error (Python daemon) -> local only, one toast.
7. Pure helper tests: `visible_tabs(layout)`, split-bounds key format, flag parse.

## Todo List
- [ ] tag bump (NOT done: v0.2.28 does not exist; built against a local patch of the herd tree, uncommitted)
- [x] flag `[desktop_ui] tab_groups` in keys.toml (the table is `desktop_ui`, not `ui`); default off. No settings toggle line (YAGNI)
- [x] shared gutter + split_frame (layout_view.rs) + tab_chip/chip_frame (topbar.rs) extraction; flag-off screenshots NOT compared (not run)
- [x] group_view + group_bar (doc tabs: chip + stub text)
- [x] attach all visible (workspace_app attach_visible), focus sync (group_focus.rs: select_tab / focus_pane / bar click -> layout.focus), colour bar
- [x] outer divider drag + save (Drag::Split scope Inner|Outer, layout.set_ratio on release, double click 0.5)
- [x] unit tests for pure helpers (group_focus, drag key, ui_config flag)

## Result notes
- Verified (ran, capped): `cargo test -p drover-desktop-native` 170 passed; `cargo build -p drover-desktop-native` (dev) ok.
- Remote spaces (id with ":" or machine set) keep the old UI (`is_local_space`).
- Python daemon: layout.* errors give ONE toast per run, then silent.
- Not done: chip close "on hover" (only on the active chip, as the top strip); keymap next/prev tab across groups (phase 7).
- Not verified: any visual/interactive behaviour (GUI not launched).

## Success Criteria
- `cargo test -p drover-desktop-native group` (capped, alone). `cargo build` of the bin once at end of phase (capped).
- Manual (not run yet): flag off = unchanged; flag on, 2 groups, resize window -> boundaries stay; switch space ->
  other tree shows; restart daemon -> same tree and ratios.

## Risk Assessment
- Many terminals visible -> more paint + resize RPCs; same as many inner splits today. Watch DROVER_NATIVE_TRACE.
- Two windows with different sizes fight over pane size (existing behaviour, unchanged).

## Security Considerations
- None new (UI only).

## Next Steps
Phase 5 adds drag and drop of tabs.
