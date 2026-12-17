# Phase 8: Remove Tauri and GPUI

Status: done in code (2026-12-03). The user asked to remove Tauri and GPUI now; the parity checklist below was not
run by hand. Backups of the uncommitted work before the removal: session scratchpad `backup-before-remove/`.

Done:
- drover-web launcher: Tauri deps, `tauri.conf.json`, `bridge.js`, `bridge_commands.rs`, capabilities/permissions/splash
  removed; `window_choice.rs` -> `electron_window.rs` (Electron only, browser fallback); `DROVER_WINDOW` ignored with a
  notice; Windows icon through `embed-resource`; installer runtime `tokio` instead of `tauri::async_runtime`.
- drover-desktop: `rust/` deleted, GPUI CI/release jobs removed; README.
- herd: bundle script, install.sh, CI apt steps, `open_app_window.py`, docs, design (features.json one column,
  gen-tokens web only).

## Parity checklist (manual, Linux + Windows)
- [ ] every `features.json` row done in React (phase 6)
- [ ] folder picker, open config, theme title bar, links open outside (phase 1)
- [ ] update from the previous release installs and starts Electron (phase 2)
- [ ] tray / hotkey / notifications (phase 3); Browser + Design Mode (phases 4-5)
- [ ] one week of daily use on Electron without falling back to GPUI

## Requirements
- Launcher: default window = Electron; `window_choice.rs` removed; Tauri deps and `bridge.js` removed from
  `drover-web/rust/crates/drover-desktop` (keeps only launcher + daemon link), or launcher moved to drover-core.
- drover-desktop: delete `rust/` (GPUI crate, vendor patches, CI jobs); repo holds only `electron/`.
- herd: `assemble-bundle.sh` drops `drover-native` and `drover-window`; `features.json` columns become one; docs
  (`system-architecture.md`, roadmap, changelog) say Electron is the desktop app; README of each repo updated.
- Native-only code paths in herd that exist for GPUI (`drover-proto` client bits used only by native) reviewed;
  keep what the CLI/TUI still use.

## Success criteria
- Fresh install and update on Linux/Windows open Electron; no reference to drover-native or Tauri left
  (`grep -ri "tauri\|drover-native"` clean except changelog).

## Risks
- Users on old versions with `DROVER_WINDOW=native` set -> launcher ignores it with a one-line notice.
