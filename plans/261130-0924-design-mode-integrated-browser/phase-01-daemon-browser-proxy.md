# Phase 1 - Daemon browser proxy + safety

Priority: high (everything depends on it). Status: done in code (manual check not run). Repo: `herd`.

## Context
- `src/drover/daemon/web_ui_routes.py` (how routes are added), `web_server.py` (auth), `aiohttp` is already a dependency.

## Requirements
- `browser.open {port | url}` RPC -> `{token, base_path}`; route `/browser/<token>/{tail}` proxies to the target.
- Rewrites: HTML responses get `<script src="/browser/picker.js">` before `</body>`; remove `X-Frame-Options`, CSP `frame-ancestors`.
- WebSocket upgrade passes through (Vite/Next HMR).
- Redirects and absolute URLs that point to the target are rewritten to the proxy path.
- Token is bound to the authenticated session and expires; closing the view revokes it.

## Architecture
`browser_proxy.py` (aiohttp client + streaming), `browser_tokens.py` (token -> target), `picker.js` served static from the daemon.

## Files
- Create: `src/drover/daemon/browser_proxy.py`, `browser_tokens.py`, `src/drover/web/picker.js` (placeholder here, real in phase 3), `tests/test_browser_proxy.py`
- Modify: `web_server.py` / routes registration; `docs/system-architecture.md`

## Steps
1. Target validation: loopback only, port range check, resolve host and reject non-loopback IPs (also after redirects).
2. HTTP proxy with streaming; HTML injection only for `text/html`; keep gzip handling correct (decode, inject, re-encode or drop encoding).
3. WebSocket proxy.
4. Token lifecycle + RPC; tests against a tiny aiohttp test server (HTML, redirect, websocket echo).
5. Docs.

## Todo
- [ ] validation + tests (SSRF cases: `169.254.*`, redirects to LAN, DNS names resolving to private IPs)
- [ ] HTTP proxy + injection tests
- [ ] WS proxy test
- [ ] token lifecycle
- [ ] doc

## Success
- Test suite for proxy passes (one file, capped). Manual: a Vite dev server shows inside `/browser/<token>/` with HMR working (not run yet).

## Risks / security (important)
- SSRF: the proxy must never reach non-loopback hosts or cloud metadata IPs. Test it explicitly.
- Cookie and storage mixing: dev app runs under the UI origin path; use a distinct path prefix and `Set-Cookie` path rewrite; document the limitation (same origin as the Drover UI is a real risk: a hostile dev page could call Drover RPC). Consider a separate port/origin for the proxy to isolate it. Decide before coding.
- Large or streaming responses (SSE): stream, do not buffer.
