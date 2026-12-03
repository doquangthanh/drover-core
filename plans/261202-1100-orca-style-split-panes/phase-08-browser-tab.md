# Phase 8 - Browser tab (the big risk)

## Context Links
- `plans/261130-0924-design-mode-integrated-browser/` (daemon proxy + web Design Mode; its phase 4 = native handoff)
- `drover-desktop/.../Cargo.toml` (gpui =0.2.2, no webview crate)
- gpui-component WebView (wry wrapper): https://longbridge.github.io/gpui-component/docs/components/webview
- gpui-wry (experimental): https://docs.rs/gpui-wry

## Overview
Priority P2. Status: option A done (code + capped tests; manual check not run). Spike B: decided NOT to do (user: no wry, no webview dependency). The browser doc kind exists in the model from phase 1; this phase decides how its body is drawn.

## Key Insights
- Verified: GPUI 0.2.2 (our pin) has no webview; the desktop crate has no wry/webview dependency.
- From search (not verified by build): gpui-component's WebView and `gpui-wry` overlay a wry native child webview on
  the bounds of a GPUI element. Known wry limits (assumed, check in spike): Linux child webviews need GTK/WebKitGTK and
  X11 (Wayland child windows not supported); a native child always draws ABOVE GPUI content, so menus, hover cards
  and drag previews over it get hidden; mouse events over it never reach GPUI (drag-drop onto that group breaks).
- RAM: each WebKit/WebView2 instance costs ~100+ MB. User's machines are low-RAM.

## Options
| | Option | Inside split? | Cost | Risk |
|---|---|---|---|---|
| A | Card + handoff: tab shows URL, title, "Open in browser" / "Open in Drover web UI (Design Mode)" | card yes, page no | 3h | low |
| B | wry child webview positioned on the group body (via gpui-component or own ~150-line glue) | yes | 6h spike + ~2-3 days | high (Linux Wayland, z-order, RAM, focus) |
| C | Headless Chrome + CDP screencast painted as image | yes | days | high RAM/CPU, input mapping |
| D | Separate wry top-level window synced to group bounds | looks like it | 2 days | window stacking bugs per OS |

## Recommendation
Ship A now (fits the existing design-mode plan; no new native deps). Run B as a time-boxed spike (6h) on Windows first,
behind `[ui] browser_webview = false`; adopt only if: hides while drag/menus are open, works on Windows + Linux X11,
falls back to A on Wayland. C and D rejected (RAM, complexity).

## Requirements (A)
- `browser` doc props `{url}`; opener: palette "Open browser tab", "/" picker entry when the query looks like a URL
  or `localhost:PORT`.
- Body card: URL (editable), reachability dot (daemon HEAD check optional: YAGNI, skip), buttons: open in system
  browser; open in web UI Browser view (when plan 261130-0924 phase 1-2 exist; else hidden).
- URL allow-list: http/https only (daemon validates in `layout.open`, phase 3).

## Requirements (B spike, only if user funds it)
- Throwaway branch; measure RAM, check Wayland/X11, z-order with hover card and drop preview; report go/no-go.

## Related Code Files
- Modify: `src/doc_tabs.rs` (browser card), `palette_search.rs`/`actions.rs` (opener), `quick_open.rs` (URL entry)
- Spike only: new `src/browser_webview.rs` + optional dep (not merged without approval)

## Implementation Steps
1. Card body + open actions (reuse existing "open URL in system browser" helper if present; grep `open_url` found none
   -> add a tiny platform helper in `platform/`).
2. Opener entries.
3. Tests: URL normalise (`localhost:3000` -> `http://localhost:3000`), scheme rejection.
4. (Spike B on approval.)

## Todo List
- [x] browser card + actions (`browser_tab.rs`; "Open in Drover web UI" hidden, design-mode plan not built; URL not editable: YAGNI)
- [x] openers (palette "Open browser tab" opens the quick-open picker; "/" picker shows "Open <url>" for an address)
- [x] URL tests (`browser_tab_tests.rs`, `quick_open_tests.rs`)
- [x] decision on spike B: NOT doing it (user)

## Success Criteria
- `cargo test -p drover-desktop-native browser` (capped). Manual (not run yet): browser tab sits beside a terminal,
  "Open" launches the system browser.

## Risk Assessment
- Users expect a live page (Orca has one). A is a visible gap: say so in What's New and parity row.

## Security Considerations
- Only http/https; no `file:`/`javascript:`. If B lands: no IPC bridge, no devtools by default, loopback-only per
  design-mode plan.

## Next Steps
Phase 9 rollout.
