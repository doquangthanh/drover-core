# Phase 2 - Web: Browser view and toolbar

Priority: high. Status: done in code (manual check not run). Repo: `drover-web/frontend`. Needs phase 1.

## Context
- Views are registered via `views/view-registry.ts` and `register.ts` files; Files view has the agent dock (`files/agent-dock.tsx`) to reuse.

## Requirements
- New view "Browser": address box (localhost port or URL), back/forward/reload, the iframe, Design Mode toggle.
- Remembers last URL per space. Suggests ports seen in agent output (`localhost:NNNN`) as one-click chips.
- Agent dock beside it, like Files, so page and agent are on screen together.
- Phone: stacked layout, Design Mode via tap.

## Files
- Create: `src/browser/{browser-view.tsx,browser-store.ts,browser-logic.ts,browser-logic.test.ts,register.ts}`
- Modify: `views/view-registry.ts` (or wherever views are listed), `shell` nav entry, styles

## Steps
1. `browser-logic.ts`: parse input (`3000`, `localhost:3000/x`, reject others) + vitest.
2. Store (url per space, token) and `browser.open` / revoke on close.
3. View with iframe (`sandbox="allow-scripts allow-same-origin allow-forms"` unless phase 1 decides on a separate origin).
4. Port suggestions from terminal output (reuse the path-ref scanning pattern in `files/path-refs.ts`).
5. Add dock and nav entry; add `design/features.json` row (web done, native "handoff").

## Todo
- [ ] logic + tests
- [ ] store + RPC
- [ ] view + dock
- [ ] port chips
- [ ] typecheck + new spec

## Success
- Open `3000` -> app renders; reload works; closing the view revokes the token. Manual (not run yet).

## Risks
- Pages that break inside iframes (frame-busting JS): document; offer "open in new tab".
