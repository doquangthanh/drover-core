# Phase B: agent sees the page

## Requirements
- `dr browser screenshot | console | dom [selector] | click <selector> | type <selector> <text> | open <url> | reload`
  for the space of the calling pane; output plain text (screenshot: a PNG path the agent can read).
- Works on the Browser page of that space in the Electron window; without the window: a clear message.
- No arbitrary JavaScript from the agent; text output capped.

## Design (proposed)
dr (CLI) -> daemon RPC `browser.agent` -> Electron control endpoint (127.0.0.1, token in `<state>/electron-control.json`)
-> the space's page (capturePage, page log of phase 5, executeJavaScript of fixed helpers only).

## Success criteria
- Tests for argument checks and output caps; live: an agent pane runs the commands on a test page.

## Outcome (2026-12-04)
- Flow: `dr browser <action>` (Python CLI, `cli_commands_browser.py`, caller from `DR_PANE_ID`) -> daemon RPC
  `browser.agent` (`methods/browser_agent.rs`: checks the action, finds the caller's space, emits `browser_agent`,
  waits up to 30s on a oneshot) -> the Electron window's UI (`browser/browser-agent-relay.ts`) -> IPC
  `drover:browser-agent` (`browser-agent-rules.ts` checks, `browser-agent.ts` runs fixed helper scripts with the
  selector / text as JSON data) -> `browser.agent_reply`. A normal browser UI never answers; the CLI then says to open
  the desktop app.
- Actions: open (the Browser view's own open, so the user sees the same page), reload, back, forward, url, screenshot
  [--selector], console, network, dom [selector] (interactive elements with selectors + page text, capped), click,
  type [--enter]. Agent instructions (`dr skill`) have a short section.
- Like Claude Code Desktop, the page is shown beside the agent (side panel, or the Browser view on a narrow window)
  when an agent opens a page or takes a screenshot, but never by switching the user to another space.
- Found live: Chromium on Linux paints no hidden page. capturePage, CDP Page.captureScreenshot (also with
  fromSurface false / captureBeyondViewport), a view moved outside the window, a view below the UI (it covered the UI)
  and a view 1px inside the edge (UnknownVizError) all failed. So screenshot needs the page on screen; the others work
  hidden. Enter is dispatched in the page (keydown, form submit unless cancelled, keyup): window input events do not
  reach a hidden page.
- Checks run: daemon `browser_agent` tests 3/3 (capped cargo), Electron `browser-agent-rules` 2/2, CLI parser + skill
  pytest 13/13, web and Electron tsc exit 0, builds. Live with a second test daemon and window (not the user's): no
  window -> timeout message after 16s; url with no page -> error; open; dom outline; console; network; click link;
  back; click on a missing selector -> error; type + Enter -> page handler ran; screenshot of the page and of one
  element (looked at); open shows the Browser panel beside the agent; screenshot from Settings brings it back;
  screenshot of another space -> error, dom there works.
- Not run: the installed `dr` binary (the dev build has no `dr-py` beside it, same for every Python command); a real
  agent using it; macOS / Windows (a hidden page may capture there); full test suites.
