# Phase 1: Electron shell + bridge parity with Tauri

Status: done in code (2026-12-03). Priority: high.

## Context
- Tauri window to match: `drover-web/rust/crates/drover-desktop/src/{main.rs,daemon_link.rs,bridge_commands.rs,bridge.js}`.
- Bridge users in the UI: `core/theme.ts`, `views/settings-file-panel.tsx`, `terminals/terminal-registry.ts`,
  `overlays/folder-picker-desktop-bridge.ts`, `overlays/pywebview.d.ts`.

## Requirements
- `drover-desktop/electron/`: Electron (latest stable), TypeScript, esbuild, vitest.
- Daemon link (port of `daemon_link.rs`): state dir rules (`DROVER_STATE_DIR`; Windows `%LOCALAPPDATA%\drover`;
  Linux `$XDG_STATE_HOME` or `~/.local/state/drover`), read `daemon.json`, check `/health`, follow port/token changes
  and reload the window. Start the daemon only if launched without the `drover` launcher (dev runs).
- Same window as Tauri: 1440x900, min 360x480, background `#131518`, title "Drover", remembers size/position.
- Preload exposes `window.pywebview.api` with the same 4 actions so the UI needs no change:
  `pick_folder(start)` (dialog), `open_path(path)` (`shell.openPath`, config files only, same checks as Rust),
  `platform()`, `set_dark_title(dark)` (`nativeTheme.themeSource`). Port `bridge.js` behaviour if it adds more.
- Navigation: only the daemon origin; other links open in the system browser (http/https only).
- Single instance: second launch focuses and passes its hash/args.

## Security
- `contextIsolation`, `sandbox`, no `nodeIntegration`; preload uses `contextBridge` + `ipcRenderer.invoke` only;
  main validates every IPC argument. Token never logged.

## Files
- Create: `electron/{package.json,tsconfig.json,electron-builder.yml}`, `src/main.ts`, `src/daemon-link.ts`,
  `src/bridge-actions.ts`, `src/preload-ui.ts`, `src/window-state.ts`, tests for daemon-link and bridge-actions.
- Modify: `drover-desktop/README.md`.

## Success criteria
- vitest: state dir per platform, daemon.json parsing, port-change follow, open_path checks.
- Manual: Electron window shows the UI; folder picker, theme title bar, open config file work as in Tauri.

## Outcome (2026-12-03)
- Code: `drover-desktop/electron/src/` (`main.ts`, `daemon-paths.ts`, `daemon-link.ts`, `nav-guard.ts`,
  `bridge-actions.ts`, `window-state.ts`, `preload-ui.ts`), Electron 45.6.0, esbuild bundles to `dist/*.cjs`.
- No drover-web change needed: the preload gives the same `window.pywebview.api`.
- Checks run: `tsc --noEmit` exit 0; vitest 16/16; build ok; smoke run against the live daemon over CDP: UI loaded and
  connected, bridge has 4 actions, `platform()` = linux, `open_path("/etc/passwd")` = false, `require` absent in the
  page, `file:` navigation blocked, window state saved on close. Electron PSS with the real UI: 290 MB (8 processes).
- Not run: folder picker dialog and dark title bar by hand; Windows; daemon start path (a daemon was already running).
- Note: vitest 5 needs `vite` as a dev dependency (peer), added at drover-web's version 8.3.8.
