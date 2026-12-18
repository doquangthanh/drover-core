# Phase A: auto dev server

## Requirements
- Watch the terminals of the shown space; when a dev server prints its URL (`Local: http://localhost:5173/`,
  `ready on http://127.0.0.1:3000`, ...), the Browser (Design) pane opens it by itself when it is empty or showing
  an address it opened by itself. A URL typed by the user is never replaced.
- The same server printing its URL again (restart) reloads the page; a new port is followed.
- "Dev servers" menu in the Browser bar: servers seen in the terminals (open), configurations of
  `.claude/launch.json` and `package.json` scripts dev/start/serve (start in a new terminal tab named after it,
  stop = close that tab).

## Files
- web `browser/dev-server-logic.ts` (+ test): `serverUrls(lines)`, `launchConfigs(json)`, `packageScripts(json)`,
  `commandOf(config)` (shell-quoted).
- web `browser/dev-server-watch.ts`: poll the space's panes (`recentLines`) while the Browser view is shown.
- web `browser/dev-servers-menu.tsx`.

## Success criteria
- vitest for parsing and commands. Live: start `python3 -m http.server` in a terminal printing a URL -> the page
  opens by itself; restart on another port -> it follows; the menu starts a launch.json config.

## Progress (2026-12-03) — paused by the user for a UI redesign
- Done in code: `dev-server-logic.ts` (`serverUrls` with announcement words, `unwrapLines` by pane cols, `followStep`,
  `planFollow`: the page follows ONE pane, another pane takes it only when it starts a server now, a page opened by
  hand is left alone; `parseJsonc`, `launchConfigs`, `packageScripts`, `shq`), `dev-server-watch.ts` (pane.read for
  every pane, 1.5 s), `dev-servers-menu.tsx` (seen servers, Start / Stop launch.json and package.json configs; Start
  follows the new tab's pane), `Pane.cols/rows` type, Browser bar "Dev servers ▾", store `followed` / `followPane`.
- Checks run: dev-server-logic vitest 8/8, web tsc exit 0, build. Live (second Electron window): a server started in
  a never-shown tab opened by itself (pane.read path); port change followed; same-port restart reloaded the page; a
  typed address was kept; with several servers alive the page no longer jumps (stable 12 s); new server in a new tab
  -> taken; restart in another tab -> taken; menu "Start docs" (launch.json) -> page opened 47128.
- Found and fixed live: lines cut at the pane width hid URLs; URLs in agent chat were taken for servers; following
  "any changed pane" made the page jump between servers.
- Not finished: menu showed "Start docs" while a `docs` tab existed (Stop not confirmed); the menu closes when the
  window loses OS focus (expected for menus); a temporary view-change trace was added to `store.ts` to hunt a view switch and removed.

## Finish (2026-12-14)
- Stop/Start: a config counts as running when a live pane of the space was started with its command (tab renamed
  or not), else when a tab has its name (`runningTabOf`, tested). Checks run: dev-server-logic vitest 10/10.
- Not run: live click on Stop in the Electron window.
