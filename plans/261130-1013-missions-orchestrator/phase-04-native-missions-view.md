# Phase 4 - Native Missions view

Priority: high (user wants parity). Status: todo. Repo: `drover-desktop`. Needs phase 1; can run beside phase 3.

## Context
- Views live in `crates/drover-desktop-native/src/views/*`; RPC replies are queued and applied in `sync` (no GPUI context
  in `rpc_reply`); overlays pattern: `broadcast.rs`, `views/changes/git_ai.rs`. Parity table: `design/features.json` (herd).
- Native cannot be run in a virtual screen on this machine (no GPU surface in Xephyr), so the user checks it by eye.

## Requirements
- Same screens as the web: list, detail with members and reports, create dialog, actions, roll-up glyphs.
- Open a member's pane / Changes from the table.

## Files
- Create: `views/missions/{mod,list,detail,create}.rs` (+ pure fns with `cargo test`)
- Modify: `views/mod.rs`, topbar/sidebar entry, `workspace_app.rs` (event + sync), parity rows

## Todo
- [ ] pure logic + tests
- [ ] list + detail
- [ ] create dialog
- [ ] actions
- [ ] parity rows (`check-parity.mjs`)
- [ ] user checks by eye (demo script like `native-demo.sh`)

## Success
- `cargo test` (capped, `-j1`) passes, `cargo check` clean, user confirms the screens.

## Risks
- Text input sizing and focus bugs are only visible by eye: keep dialogs on the existing `TextInput` patterns.
