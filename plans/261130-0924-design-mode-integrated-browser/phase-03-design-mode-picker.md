# Phase 3 - Design Mode picker and send to agent

Priority: high. Status: done in code (manual check not run). Repos: herd (serves `picker.js`), drover-web. Needs phases 1-2.

## Requirements
- Toggle on: hover highlights an element (overlay box + tag/class label); click selects it (no page click-through); Esc turns off.
- Captured per element: outerHTML (trimmed, max ~4 KB), 1 level of parent and children, a stable CSS selector, bounding box, a whitelist of computed styles (color, font, spacing, display, size), text content (trimmed).
- Source hint when available: React `__source` / `_debugSource`, Vue `__file`, Svelte `data-svelte-*`, else none.
- Send to the chosen agent pane as one text block (same bracketed-paste path as `sendSelectionToAgent`), user then types the request.

## Architecture
```
picker.js (in page)  --postMessage {type:"drover-pick", payload}-->  browser-view.tsx
browser-view  -> design-pick-logic.ts (format text, limits) -> pickAgentPane -> Input to pane
```
Message origin checked: only the iframe's own window and the proxy path.

## Files
- Create/replace: `herd/src/drover/web/picker.js`; web: `src/browser/design-pick-logic.ts` (+ test), `src/browser/design-toolbar.tsx`
- Modify: `browser-view.tsx`

## Steps
1. picker.js: overlay, event capture (capture phase, preventDefault), selector builder (id, data-testid, then tag + nth-of-type path).
2. Source-hint extraction per framework (best effort, each optional).
3. `design-pick-logic.ts`: format block like
   ```
   [Design Mode] <button class="btn primary"> at http://localhost:3000/checkout
   selector: main form button.primary
   source: src/Checkout.tsx:88 (React dev build)
   styles: color #fff; background #1a73e8; padding 8px 16px; font 14px/20px Inter
   html: <button ...>Pay</button>
   ```
   with size caps, plus vitest.
4. Wire toggle, message handler, send; toast "Sent to <agent>".
5. Manual test on a Vite React app and a plain HTML page.

## Todo
- [ ] picker.js
- [ ] formatter + tests
- [ ] toolbar + send
- [ ] manual check on 2 apps

## Success
- Click a button -> agent pane receives the block; selector resolves back to that element (test in jsdom).
- Not claimed until run manually.

## Risks / security
- Page JS can fake `postMessage`: accept only from the iframe window and validate shape and size.
- Sending page HTML to an agent may include secrets rendered on the page: user sees a one-line preview before send (setting to skip).
- Screenshots: deferred; needs a way to give an image to a terminal agent.
