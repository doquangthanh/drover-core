# Phase 4 - Native: hand off to the web UI

Priority: low. Status: done in code (manual check not run). Repo: `drover-desktop`. Needs phases 1-3.

## Why this shape
GPUI has no embedded browser (assumption, not verified on every OS). Embedding a webview would be a large, risky change.
Drover already hands some things to the web UI ("a file outside the pane's folder opens in the web UI"), so Browser follows the same pattern.

## Requirements
- Command "Open browser (Design Mode)" in the palette and Files/Terminal context: opens the web UI Browser view for the current space in the default system browser, with the URL as a hash (like `files/open-from-hash.ts`).
- Picked elements still go to the same agent pane (the web UI talks to the same daemon).

## Files
- drover-desktop: `plugin_actions.rs` or `actions.rs` (new action), `palette_search.rs` entry, small pure fn for the URL + `cargo test`
- drover-web: `src/browser/open-from-hash.ts` (+ test), reuse the pattern of `files/open-from-hash.ts`
- herd: `design/features.json` row: web `done`, native `done` with note "opens the web UI"

## Todo
- [ ] hash parser (web) + test
- [ ] native action + URL builder test
- [ ] parity row, run `design/check-parity.mjs`

## Success
- Palette action opens the browser at the right space and port (manual, not run yet); parity check passes.

## Open question
- If you want a truly embedded browser in native later, plan a separate spike (wry/CEF) and decide on RAM cost first.
