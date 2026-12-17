# Phase 5: CDP extras (screenshot, console, network)

Status: done (code, uncommitted). Priority: medium.

## Requirements
- On pick: `capturePage(rect)` -> PNG in `<state_dir>/browser-shots/` (keep 50, cap 2000x2000 px); path added to the
  pick text as `screenshot: <path>`.
- `webContents.debugger` (CDP `Runtime`, `Log`, `Network`): last 50 console errors/warnings and last 50 failed
  requests per tab; checkboxes in the pick bar to include them. Only shown in Electron.

## Files
- desktop: `electron/src/{browser-cdp.ts,shots.ts}` (+ ring buffer / pruning tests).
- web: `design-pick-logic.ts` (optional sections), `design-pick-bar.tsx`, tests.

## Success criteria
- vitest for formatting and caps. Manual: page with a JS error and a 404 -> both in the text; screenshot opens.

## Risks
- Debugger attach fails while DevTools is open on that view -> skip extras with a note.

## Outcome (2026-12-03)
- Electron: `shots.ts` (element box + 8 px, clipped to the page, max 2000x2000; `shot-<utc>-<tab>.png`, newest 50),
  `page-log.ts` (ring of 50, CDP console/exception/log lines, failed requests: status >= 400 or loading failed, not
  cancelled), `browser-cdp.ts` (`webContents.debugger` attach 1.3; reset on each new document; a note when attach
  fails or detaches). `browser-views.ts` adds `extras {screenshot, thumb, console, network, note}` to each pick,
  captured 150 ms after the click so the highlight box is gone. `openShot(path)` opens only files in `browser-shots`.
- drover-web: `readExtras`, `formatPick(..., extras, include)` (screenshot path, console and failed-request lists),
  store `extras` + `include`, `pick-extras-row.tsx` (thumbnail opens the file; checkboxes, disabled when empty).
- Checks run: electron tsc exit 0, vitest 30/30; web `browser-logic.test.ts` 11/11, full `tsc --noEmit` exit 0, build;
  live (test daemon + Electron + CDP): page with a warning, an uncaught error, a 404 image and a 501 POST -> pick bar
  shows Console (2) and Failed requests (2) with those lines, thumbnail, PNG 111x59 written; `openShot` refuses
  `/etc/passwd` and a `..` path.
- Seen once, not reproduced in two more tries: right after reloading the UI and opening a `#browser` link, the view
  left Browser and the first pick did not show. Cause unknown.
- Not run: opening a screenshot in the system viewer (would pop a window); sending a pick with extras to a real agent;
  DevTools-open-on-page note; Windows/macOS; full web vitest.

## Follow-up (2026-12-03, user request): Design Mode like Claude Desktop
- Asked: "layout like Claude Desktop, Design Mode on the right, clicking an element fills it into Claude at once".
- drover-web: `browser-view.tsx` puts the agent dock first (left) and the page right; when the dock shows a pane
  (wide screen, dock not hidden) a pick goes straight to that pane (`sendPick(space, paneId)`: paste without Enter,
  toast "Added to …", focus its terminal) and Design is turned on again. No pane beside the page, or a phone: the
  pick bar as before. `files/agent-dock.tsx`: `dockedPane()` shared by the dock and the auto-fill.
- Checks run: web `tsc` exit 0, vitest `src/browser/` + send-to-agent 18/18, build. Live in Electron with a fake agent
  (`cat` pane chosen in the dock): dock x=268 left of page x=736; Design + click -> no pick bar, toast "Added to
  fake-agent", keyboard in the dock terminal, page back in picking mode (crosshair); `pane.read` shows two pasted
  `[Design Mode] <form.checkout> …` blocks after two clicks.
- Open: a test click on `h1` was reported as `<form.checkout>` (the click had no mouse move before it; the picker may
  use the last hovered element). Not checked with a real mouse. The window was used by hand during the run.
