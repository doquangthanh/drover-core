---
title: Electron as the only Drover app shell (replaces the Tauri and GPUI windows)
status: in-progress
created: 2026-12-03
---

# Electron as the only app shell

Goal: one React UI (today's drover-web) in one desktop shell (Electron) on Windows/Linux (macOS later). The Tauri
window and the GPUI window (`drover-native`) are removed. Phones keep using the same UI served by the daemon (+ PWA).
Reason: every feature is built twice today (web + GPUI, see `design/features.json`), and the Browser/Design Mode
needs real Chromium (WebContentsView, CDP).

## Decisions (user, 2026-12-03)
- Electron replaces Tauri and GPUI. Code in `drover-desktop/electron/`.
- Mobile: Electron does not run on iOS/Android. Phones use the daemon-served UI in a browser, installable as a PWA.
  Capacitor (store app) is out of scope for now.
- "No web" means no separate browser product; the daemon still serves the UI build (needed by phones).
- Assumed: `drover` stays a small Rust launcher (Tauri removed) that starts the daemon, then the Electron app.

## Facts read from code
- Tauri window: `drover-web/rust/crates/drover-desktop/` (414 lines): `launcher.rs` (`drover <args>` = `dr <args>`,
  self-install), `daemon_link.rs` (find/start daemon, follow port changes), `window_choice.rs` (GPUI default),
  `bridge_commands.rs` (4 actions via `window.pywebview.api`: pick_folder, open_path, platform, set_dark_title).
- Web UI uses that bridge in `core/theme.ts`, `views/settings-file-panel.tsx`, `terminals/terminal-registry.ts`,
  `overlays/folder-picker-desktop-bridge.ts` (types: `overlays/pywebview.d.ts`).
- Daemon: `<state_dir>/daemon.json` `{port, token}` (`drover-proto/src/client.rs:43-62`); UI at `/?token=`; `/health`;
  `server.info.version`.
- Bundle: `herd/scripts/assemble-bundle.sh` joins `dr`, `web_dist`, `drover-window` (Tauri, as `drover`), `drover-native`.
- GPUI-only work in flight: plan `261202-1100-orca-style-split-panes` phases 4-9 (tab groups, drag split, doc tabs,
  quick open, chords, browser tab) target GPUI.

## Architecture
```
drover (Rust launcher, no Tauri) ── ensure daemon ── spawn Electron app (args/hash passed on)
Electron main ── daemon.json ── BrowserWindow ──► http://127.0.0.1:<port>/?token=..  (React UI)
   ├─ preload-ui: window.pywebview.api (same 4 actions) + window.droverDesktop (browser views, notifications)
   ├─ follow daemon port changes, single instance, tray, global hotkey, notifications
   └─ WebContentsView per Browser tab ──► any http(s) URL; picker.js via bridge; CDP extras
Phone ──► same UI from the daemon (tailnet) ── PWA; Browser tab uses iframe + proxy (already built)
```

## Phases
| # | Phase | Repos | Status |
|---|-------|-------|--------|
| 1 | [Electron shell + bridge parity with Tauri](phase-01-electron-shell-and-bridge.md) | desktop | done (folder picker / title bar not tried by hand) |
| 2 | [Launcher, bundle, updater, CI](phase-02-launcher-bundle-and-ci.md) | web (launcher), herd, desktop | done (CI not run on GitHub; Windows not tried) |
| 3 | [Desktop features: tray, hotkey, notifications](phase-03-desktop-features.md) | desktop, web | done (tray not seen: AppIndicator off here) |
| 4 | [Browser on WebContentsView + picker bridge](phase-04-native-browser-view.md) | desktop, web, herd | done (code, uncommitted) |
| 5 | [CDP extras: screenshot, console, network](phase-05-cdp-extras.md) | desktop, web | done (code, uncommitted) |
| 6 | [Port GPUI-only features to React](phase-06-port-gpui-features-to-react.md) | web, herd | done (code, uncommitted) |
| 7 | [Mobile: PWA + touch pass](phase-07-mobile-pwa.md) | web, herd | done (code, uncommitted; real phone not tried) |
| 8 | [Remove Tauri and GPUI](phase-08-remove-tauri-and-gpui.md) | all | done in code 2026-12-03 (user asked; parity checklist not run by hand) |

Order: 1 -> 2 (ships Electron as an opt-in window) -> 3/4/5 -> 6 -> 7 -> 8 (only after the parity checklist).
Rough size (guess): 4-6 weeks. RAM (guess): 300-700 MB vs 133 MB measured for drover-native.

## Key risks
- Bundle and every update grow by ~100 MB (Electron). Low-RAM machine: all installs/builds in the capped scope.
- Losing GPUI terminal smoothness; xterm.js with WebGL addon (already used) is the replacement.
- WebContentsView draws over the page: hide it while modals/menus are open.
- Old installs that autostart `drover.exe server run`: launcher keeps that hand-over (phase 2).
