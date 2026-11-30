# Phase 5 - Native view

Priority: high (parity). Status: code done (164 native tests pass, cargo check clean); not yet seen by eye. Repo: `drover-desktop`. Needs phase 2; parallel with phase 4.

## Requirements
- Same screens and actions as the web view, with the existing widgets (`TextInput`, overlays like `views/changes/git_ai.rs`).
- Parity rows in `design/features.json` (herd); `check-parity.mjs` passes.
- The user checks by eye (a demo script like `native-demo.sh`): native cannot run in a virtual screen here.

## Todo
- [x] pure logic + `cargo test`
- [x] list + detail + tasks table
- [x] mail feed + gates + actions
- [x] settings toggle
- [x] parity rows
- [ ] user check by eye (`runs-native-demo.sh`)

## As built / differences
- Files: `src/orch/{mod,types,logic,actions,view,view_task,new_run}.rs`; `View::Runs` in `views/mod.rs`, a sidebar row with the needs-you count, a palette command, `DroverApp.orch`, the `orch`/`state` events applied next to the chat ones.
- No task graph: the table lists each task's dependencies. Gates and questions that have no options are answered with the CLI (a hint is shown); with options they are buttons.
- "Stop all", "Forget all tasks" ask twice (first click arms the button) instead of opening a confirm dialog.
- The task panel is a card above the table, not a side drawer.
- The daemon's settings state now carries `orchestration.enabled` (default false in `settings.rs`), which the native view reads; the web view already read it.
- Not checked by eye: everything (native cannot run in a virtual screen here). Pure rules, event handling and compilation are tested.
