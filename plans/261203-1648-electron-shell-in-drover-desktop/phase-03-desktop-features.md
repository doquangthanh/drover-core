# Phase 3: Desktop features (tray, hotkey, notifications)

Status: done in code (2026-12-03). Priority: medium.

## Requirements
- Tray: Show/Hide, New agent, Quit window (agents keep running in the daemon). Hide-to-tray on close (setting).
- Global hotkey (default `Ctrl+Alt+D`, stored in the state dir) toggles the window.
- Notifications from daemon events over `/ws` (same event names the UI uses for "finished" / "needs permission"),
  only when the window is not focused; click focuses and opens the pane.

## Files
- `electron/src/{tray.ts,hotkey.ts,daemon-events.ts,notify-rules.ts}` (+ `notify-rules.test.ts`), `main.ts`.

## Success criteria
- vitest for notify rules. Manual: one notification per finished agent when hidden; click opens the pane.

## Risks
- GNOME without AppIndicator shows no tray -> keep close = quit window as an option.

## Outcome (2026-12-03)
- Changed from the plan: **no notifications from the window.** The daemon already sends them (`notify.rs`,
  `[notify] blocked/done/exited = [..., "desktop"]`, quiet hours); a second set would announce every change twice.
  The window adds what the daemon can't: a tray list of agents that need you (click = open that pane), the tray
  tooltip, and a taskbar flash when an agent starts waiting while the window is not focused.
- Electron: `attention.ts` (pane table from `/ws` events), `daemon-events.ts` (main-process `/ws` client,
  label `electron`, reconnects and follows the daemon), `tray-menu.ts` (menu as data), `prefs.ts`
  (`<state_dir>/electron-prefs.json`: `hideOnClose` default false, `hotkey` default `CommandOrControl+Alt+Shift+D`),
  `desktop-features.ts` (tray, global shortcut, flash), window icon in `assets/icon.png`.
- Shortcut minimizes (never hides): on GNOME without the AppIndicator extension the tray icon exists but is not shown.
  Default is not Ctrl+Alt+D: GNOME binds it to "show desktop" and takes it first (found in the live test).
- drover-web: `shell/hash-routes.ts` — hash links handled at start **and on `hashchange`** (before, only at start, so
  the phase-1 second-launch `--hash` did nothing), plus `#pane?id=..` to focus a pane.
- Bug found by a test: Node's WebSocket fires only `error` (no `close`) on a refused connection; the client now
  treats both as one disconnect.
- Checks run: electron tsc exit 0, vitest 22/22; web vitest (new file) 2/2, web full `tsc --noEmit` exit 0; live run:
  the `electron` client shows in `server.info` clients; shortcut via xdotool: focus -> minimize -> restore.
- Not run: tray icon on screen (AppIndicator extension disabled on this GNOME); taskbar flash on a real blocked agent;
  `#pane` link in the real UI (the running daemon serves the installed web build); Windows.
