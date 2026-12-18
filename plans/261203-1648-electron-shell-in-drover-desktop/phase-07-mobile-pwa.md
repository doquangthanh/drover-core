# Phase 7: Mobile — PWA + touch pass

Status: done (code, uncommitted). Priority: medium.

## Key insight
- Electron has no mobile build. Phones open the daemon-served UI (tailnet). A PWA gives an icon, full screen and
  a faster start without a store app.

## Requirements
- `manifest.webmanifest` (name, icons from `src/drover/web/` icons, `display: standalone`, theme colours) served
  by the daemon with the right MIME type; `<link rel="manifest">` in `index.html`.
- Service worker caches only the static app shell (hashed assets); never `/rpc`, `/ws`, or token URLs.
  Token handling: the installed PWA start URL must not embed the token; first open asks for it (or reuses the
  stored one) — confirm current token storage in `core/` before building.
- PWA needs a secure context: works on `localhost`; over tailnet requires https (Tailscale `serve` / certs). Document it.
- Touch pass: tap targets, on-screen keyboard over terminals, Browser view (iframe + proxy) on small screens.

## Files
- web: `frontend/public/manifest.webmanifest`, `frontend/src/pwa/register-sw.ts`, `sw.ts`, `index.html`.
- herd: daemon route/MIME for the manifest and service worker (if not served as static files already).

## Success criteria
- Chrome Android "Install app" works over the tailnet https URL; UI loads; reconnects after the daemon restarts.

## Risks
- Without https over tailnet there is no PWA install (plain browser still works).

## Outcome (2026-12-14)
- web: `public/manifest.webmanifest`, `public/sw.js` (cache-first for `/ui/assets/*` without query only, newest 150),
  `pwa-icon-192/512.png` (from `packaging/brand/drover-mark.svg`), `src/pwa/pwa-logic.ts` (tested) and `pwa-setup.ts`
  (SW registration skipped in Electron and insecure pages; token form for an installed app opened without a token,
  token kept in localStorage only for the installed app), `index.html` manifest/theme-color/apple links.
- herd: daemon route `/ui/{file}` for those four files only, `no-cache`, right MIME types (tested; route conflict test).
- Token storage confirmed: URL -> sessionStorage (per tab). Installed app: URL token or typed token -> localStorage.
- Checks run: pwa-logic vitest 3/3, cargo http tests, web tsc exit 0, build; live on a test daemon in Chrome: manifest
  200 `application/manifest+json`, sw.js active with scope `/ui/`, 7 cached files all under `/ui/assets/`, `/ui/daemon.json` 404.
- Not run: install on a real Android/iPhone; https over the tailnet; the token form in an installed app; touch pass.
