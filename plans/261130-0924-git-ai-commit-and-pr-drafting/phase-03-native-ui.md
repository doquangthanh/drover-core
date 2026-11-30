# Phase 3 - Native UI

Priority: medium. Status: code done; not yet run in the app. Repo: `drover-desktop`. Needs phase 1.

## Context
- `crates/drover-desktop-native/src/views/changes/mod.rs` (calls `git.commit`, `git.pr`), `views/text_input.rs`, `dialogs.rs`.
- RPC replies only reach the app through `rpc_reply` callbacks; no GPUI context (see `views/files/docs.rs` header).

## Requirements
- Same behaviour as web phase 2: Draft button in the commit box, PR dialog with prefilled title/body.
- Add rows to `design/features.json` (herd repo) so `check-parity.mjs` tracks them: web `done`, native `done` after this phase.

## Files
- Modify: `views/changes/mod.rs`, `main_panel.rs`, `picker.rs` (Kind::Commit removed), `workspace_app.rs`; new `views/changes/git_ai.rs` (as built: one dialog for commit and PR, no change to `dialogs.rs`)
- Modify (herd): `design/features.json`

## Steps
1. Pure fn for request keys and error text, with `cargo test` unit tests.
2. Draft button -> `rpc_reply("git.draft_commit")` -> fill `TextInput`.
3. PR dialog reusing the dialog widgets.
4. Parity table rows; run `design/check-parity.mjs`.

## Todo
- [x] logic + tests
- [x] commit box button
- [x] PR dialog
- [x] parity rows

## Success
- `cargo test` for the new module passes (capped run, `-j1`); parity check passes; manual run on a worktree (not run yet).

## Risks
- Wide `cargo` builds freeze the machine: use the capped command from `resource-limits.md`.
