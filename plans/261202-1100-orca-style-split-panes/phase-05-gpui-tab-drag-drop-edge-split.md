# Phase 5 - GPUI: drag tabs (reorder, move, drop on edge to split)

## Context Links
- Phase 4 `group_view.rs`, `group_bar.rs`; `drag.rs` (mouse-driven drags: `start_drag`/`drag_move`/`drag_end`)
- `context_menu.rs` (`tab_items`), `actions.rs` (`split`)
- Orca: drag to right edge = left/right split, bottom edge = top/bottom split; drag in bar = reorder / move

## Overview
Priority P1. Status: code done 2026-12-02 (compiles, 178 unit tests pass incl. 8 `tab_drag`); NOT visually checked, no real RPC round trip run. Behind the flag.

## Key Insights
- Verified: drags in this app are hand-made (`Drag` enum + window mouse move/up), not GPUI `on_drag`. Reuse that:
  add `Drag::Tab { item, from_group, start, moved }` so all drags share one code path.
- Hit testing needs painted bounds of each group body and each tab chip: same `canvas` trick as `split_bounds`.
- Pure geometry fn = easy unit tests without a window.

## Requirements
- Press on a tab chip + move > 4 px -> drag starts (click still selects).
- Drop targets: tab bar of any group (insert index from x) -> `layout.move`;
  group body right 25 % -> `layout.split direction=right`; bottom 25 % -> `direction=down`; rest -> move into group.
- Preview: translucent accent overlay on the target zone (half of the group for edges, whole body for center, a
  2 px insert line in a tab bar). Ghost chip follows the cursor.
- Esc cancels. Dropping on own single-tab group center = no-op.
- Terminal internal split (Orca): tab context menu "Split terminal right / down" -> existing `pane.split` on the
  tab's focused pane (verified `actions.rs` split path). Pane header split buttons already exist (verified).
- Tab context menu extra: "Move to new split right/down", "Copy tab id".

## Architecture
```
mouse down chip ─> Drag::Tab ─ move ─> drop_target(pos, bounds) -> Bar{group,index} | Edge{group,Right|Down} | Center{group}
                                 └─> preview overlay
mouse up ─> RPC layout.move | layout.split ─> daemon ─> state ─> re-render
```

## Related Code Files
- Create: `src/tab_drag.rs` (Drag::Tab handling, `drop_target` pure fn, preview overlay)
- Modify: `drag.rs` (enum variant + dispatch), `group_view.rs`/`group_bar.rs` (record bounds), `context_menu.rs`

## Implementation Steps
1. `drop_target(pos, groups: &[(id, body, bar, chips)]) -> Option<Target>` pure, with edge fraction const 0.25.
2. Variant + start threshold; record bounds maps (`group_bounds`, `chip_bounds`) like `SplitBounds`.
3. Overlay element drawn last in `group_view` when a drag is active.
4. Drop -> RPC; optimistic nothing (daemon state arrives in ms).
5. Context menu entries.

## Todo List
- [x] drop_target + tests (edges, center, bar index, outside -> None, nested groups)
- [x] Drag::Tab lifecycle + threshold + Esc
- [x] preview overlay + ghost
- [x] context menu entries (split terminal, move to new split, copy id)

## Result notes
- Files: new `tab_drag_logic.rs` (pure: drop_target, is_noop, rpc_for, preview_rect + tests), `tab_drag.rs` (bounds keys `#g|`/`#b|`/`#c|` in `split_bounds`, lifecycle, overlay, menu actions). Edited: drag.rs, group_bar.rs, group_view.rs, context_menu.rs, topbar.rs (menu arg), workspace_app.rs (2 lines), terminal_input.rs (Esc), terminal_selection.rs (no selection during tab drag), main.rs.
- Center drop = move to end of group (index huge, daemon clamps). No-op drops give no preview and no RPC. Pane header already has split buttons; no new one added.
- Menu: "Split terminal right/down" (existing `split`), "Move to new split right/down" (layout.split), "Copy tab id", only when groups are on.
- Not verified: any visual/interactive behaviour, real daemon round trip, terminal programs with mouse reporting during a drag.

## Success Criteria
- `cargo test -p drover-desktop-native tab_drag` (capped, alone).
- Manual (not run yet): drag terminal tab to right edge of a diff group -> two groups side by side; nest by dropping
  on bottom edge; reorder in bar; state survives daemon restart.

## Risk Assessment
- Fast drags over a terminal canvas: terminal selection must not start during a tab drag (check `select_start` guard).
- Drop on itself / last tab of group -> reconcile collapses the empty group (phase 1 rule), test it.

## Security Considerations
- None new.

## Next Steps
Phase 6 gives doc tabs real content.
