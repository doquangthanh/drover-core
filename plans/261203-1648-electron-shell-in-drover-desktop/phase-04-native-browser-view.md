# Phase 4: Browser on WebContentsView + picker bridge

Status: planned. Priority: high (main reason for Electron).

## Context
- Web Browser view: `drover-web/frontend/src/browser/` (iframe + proxy, postMessage).
- `herd/rust/crates/drover-daemon/src/browser_proxy/picker.js` (exits when not framed; `post()` uses postMessage).

## Requirements
- `window.droverDesktop.browser`: `open(tabId,url)`, `setBounds(tabId,rect)`, `hide`, `close`, `nav`, `design(on)`;
  events `location`, `pick`, `design`.
- One WebContentsView per Browser tab, session `persist:drover-browser`, sandboxed, separate preload.
- `preload-page.ts` exposes `window.__droverBridge`; picker.js uses it when present, else postMessage.
  Electron loads picker.js from the daemon (new token-protected route) so versions match; inject on `dom-ready`.
- UI: when `droverDesktop.browser` exists, render a placeholder and send bounds (ResizeObserver, zoom factor);
  hide the view while modals/palette are open; address box accepts any http(s) URL. Else keep iframe + proxy.

## Files
- herd: `picker.js` (bridge path), route serving it, tests.
- desktop: `electron/src/{browser-views.ts,preload-page.ts}`, `preload-ui.ts`.
- web: `browser/browser-view.tsx`, new `browser/desktop-bridge.ts`, `browser-logic.ts` (URL rules per mode), tests.

## Success criteria
- vitest: bridge chosen when present; URL rules. Rust: picker inline-safe, route needs token.
- Manual: Vite app, Design on, click -> same pick bar/text as the web build.

## Security
- Dev-server page never sees `droverDesktop`; only pick/location/design messages, validated in main like `readPick`.

## Outcome (2026-12-03)
- herd: `browser.picker` RPC returns `PICKER_JS`; the picker uses `window.__droverBridge` when present (Electron page
  preload), else postMessage to the parent (proxied iframe, unchanged).
- Electron: `browser-views.ts` (one `WebContentsView` per space tab, partition `persist:drover-browser`, only
  `clipboard-sanitized-write` permission, picker injected on `dom-ready`, events `location/loading/ready/pick/design/error`
  to the UI), `page-rules.ts` (http(s) only, no credentials, tab id, bounds, picker message checks), `preload-page.ts`,
  `preload-ui.ts` `droverDesktop.browser`. UI navigation guard lets Browser pages go anywhere http(s).
- drover-web: `desktop-bridge.ts`, `desktop-page-events.ts`, `desktop-page-frame.tsx` (empty box, the view follows its
  bounds; hidden while a dialog, the palette or a context menu is open, and when the view is left),
  `parseDesktopAddress` / `displayPageUrl`; `browser-actions.ts` and `browser-view.tsx` branch on the desktop window.
- Found in the live run: back/forward state must come from `canGoBack()/canGoForward()`; Chromium skips history entries
  added without a user gesture, so an index-based check enabled buttons that did nothing. An error page
  (`chrome-error://`) no longer replaces the typed address.
- Checks run: electron tsc exit 0, vitest 25/25; web `browser-logic.test.ts` 10/10, web full `tsc --noEmit` exit 0,
  web build; herd `cargo test -p drover-daemon browser` 12/12; live (test daemon + Electron + CDP): open by hash link,
  Design pick -> pick bar, back/forward, page hidden on other views and under the palette, dead port error,
  `file://` refused.
- Not run: full web vitest suite; Windows/macOS; HiDPI zoom bounds on a real scaled screen; sending the pick to a real
  agent from the desktop window (the pick bar is shared code with the iframe path).
