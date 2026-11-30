---
title: Integrated browser with Design Mode (click an element, send it to the agent)
status: planned
created: 2026-11-30
---

# Integrated browser + Design Mode (idea from Orca)

Goal: open the app the agent is building (a dev server) inside Drover, turn on Design Mode, click an element, and
the agent receives its HTML, computed styles, selector and (when possible) source file:line.

## Repos
- Daemon (Python, aiohttp): `herd` = `src/drover/daemon/` (`web_ui_routes.py`, `web_server.py`)
- Web UI: `drover-web/frontend/src/`
- Native (Rust, GPUI): `drover-desktop/...`

## Main problem (read from code / reasoning)
- Web UI runs in the user's browser. A page from another origin in an iframe cannot be inspected (same-origin policy).
- Native uses GPUI; no webview is available in it (not verified for every platform, assumed).
- Dev servers often run on a REMOTE machine (Drover's machines feature), so "open localhost:3000" must go through the daemon.

## Chosen approach: daemon reverse proxy + injected picker (recommended)
```
Web UI iframe -> daemon /browser/<token>/... -> http://127.0.0.1:PORT (on the daemon's machine)
                  (injects picker.js, proxies HMR websocket, drops X-Frame-Options / frame-ancestors)
picker.js --postMessage--> Web UI --> text to the agent pane
```
Same origin as the UI, so picking works, and remote dev servers work the same as local ones.
Rejected: headless Chrome + CDP streaming (heavy, much RAM, more code); plain iframe (cannot pick elements).

## Phases
| # | Phase | Repo | Status |
|---|-------|------|--------|
| 1 | [Proxy + safety](phase-01-daemon-browser-proxy.md) | herd | todo |
| 2 | [Web browser view + toolbar](phase-02-web-browser-view.md) | drover-web | todo |
| 3 | [Design Mode picker + send to agent](phase-03-design-mode-picker.md) | drover-web (+herd serves picker.js) | todo |
| 4 | [Native: open in web UI](phase-04-native-handoff.md) | drover-desktop | todo |

## Key decisions (assumptions, please confirm)
- MVP sends TEXT (HTML, styles, selector, source hint). Screenshot comes later (needs image path to the agent pane).
- Targets: only loopback (`127.0.0.1`, `localhost`, `::1`) on the daemon's machine. No arbitrary internet sites.
- Native does NOT embed a browser; it opens the browser view in the web UI (same pattern as "file outside the folder opens in the web UI").

## Out of scope (YAGNI)
- Browser profiles, extensions, devtools, multi-tab history, mobile native.
- Auto-edit loop ("click, agent fixes, reload"): the user already gets it from HMR.

## Open questions
1. Is a proxy acceptable, or must it be a real browser engine (then native webview + much more work)?
2. Should non-localhost URLs (staging sites) be allowed? Plan says no for the first version.
