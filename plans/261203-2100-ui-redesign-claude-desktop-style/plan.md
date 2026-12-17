---
title: "Drover UI redesign in the style of Claude Code Desktop"
status: done (code, uncommitted)
created: 2026-12-03
repos: drover-web (frontend), herd (design/tokens.json)
---

# UI redesign: Claude Code Desktop style

User (2026-12-03): "make the font and the layout as nice as Claude Desktop, redo the whole UI".
Choices: look + layout; warm light + warm dark themes ("auto" follows the system; the nine current themes stay);
fonts Inter (UI) + Source Serif 4 (headings, prose) + JetBrains Mono (terminals, code), OFL, bundled offline.
Not copied: Anthropic's proprietary fonts, logo, brand assets. Only the general style.

## Phases (a report after each)
| # | Phase | Status |
|---|-------|--------|
| 1 | Foundations: fonts, warm light/dark tokens + default, type scale, radius, spacing, base controls | done (code, uncommitted) |
| 2 | Shell restyle: sidebar, top bar, status bar, menus, dialogs, toasts, palette | done (code, uncommitted) |
| 3 | Layout: centre agent + right side panel (Browser/Design, Changes, Files) that opens, closes, resizes | done (code, uncommitted) |
| 4 | Views restyle: inbox, settings, changes, files, chat, agent tree, browser | done (code, uncommitted) |
| 5 | Phone/tablet check, GPUI tokens regenerate, docs, screenshots | done (code, uncommitted) |

## Rules
- Colours only through `herd/design/tokens.json` + `node design/gen-tokens.mjs` (generated files committed together).
- Each phase: web tsc, the touched vitest files, build, a screenshot of the Electron window (light and dark).
- Low RAM: one heavy command at a time, capped.

## Phase 1 outcome (2026-12-03)
- Fonts: Inter + Source Serif 4 (variable weight, latin / latin-ext / vietnamese, OFL texts beside them) in
  `frontend/src/styles/fonts/`, `@font-face` in `fonts.css`; `--ui` Inter, `--serif`, `--mono` JetBrains Mono.
- Themes: `warm-light`, `warm-dark` in `design/tokens.json` (after dark/light: the generator keeps "dark" first for
  GPUI); generated web CSS/TS and GPUI `theme_data.rs`; Ace themes `warm_light` / `warm_dark` (vendor, from the github /
  tomorrow_night templates with the warm colours). Web default: "auto" -> warm light / warm dark by the system;
  daemon default `theme = "auto"` (settings.rs + default_settings.toml). An existing settings.toml that says "dark"
  keeps dark until the user picks a theme.
- Base: 13.5px / 1.45 Inter, radius tokens, softer borders, card-coloured buttons and inputs with a focus ring,
  menus with a theme-aware shadow. Window title bar follows the theme's scheme.
- Checks run: web tsc exit 0; vitest: one unplanned full run (263 passed, 1 failed: tokens-parity, fixed by the Ace
  themes), then tokens-parity + editor-modes 5/5; build; screenshots of a second Electron window in warm light
  (workspace) and warm dark (Settings > Appearance). GPUI not built or run.

## Phase 2 outcome (2026-12-03)
- CSS only (`sidebar.css`, `workspace.css`, `overlays.css`): serif brand name and view titles; sidebar rows 34px with
  soft selection; top bar on the canvas colour, pill tabs (active = card with a hairline), hidden tab-strip scrollbar
  (the wheel still scrolls it); panes radius 12 with a soft accent ring on focus; quieter status bar; dialogs radius 16,
  serif titles, theme-aware shadow, short open animation, lighter blurred scrim; palette 36px rows; toasts on the card
  colour with the shared shadow.
- Checks run: build; screenshots of a second Electron window: warm light workspace (found and fixed: a scrollbar
  under the tab strip), warm dark with the command palette open. No TS change, so no tsc/vitest run for this phase.

## Phase 3 outcome (2026-12-03)
- `shell/side-panel-store.ts` (panel + width per device, `InSidePanel` context, `openBeside`: panel on windows >= 1100px,
  full page otherwise), `shell/side-panel.tsx` (switcher Browser / Changes / Files, open as full page, close, divider),
  `workspace.tsx` (`.ws-row`: centre + panel, only while the workspace is shown), top bar buttons toggle the panel and
  stay on screen (only the tabs scroll now, `.tabs-strip`). In the panel: Browser and Files drop their agent dock;
  Design picks go to the focused agent of the centre (`pickAgentPane`), Changes hides its worktree column.
- Checks run: web tsc exit 0, build. Live (second Electron window, 1296px): Browser panel beside the agent with the real
  page; Changes and Files in the panel; restored after reload; expand -> full page; close; Changes button opens the
  panel; at 1000px the Browser button opens the full page; a Design click in the panel reached the centre agent
  ("Added to …", Design stays on).
- Divider: 4 of 6 synthetic drags gave the right width; 2 did not (cause not found; pointer events looked normal when
  logged). To check with a real mouse.
- Test mistake: the "fake agent" was a shell pane, which picks skip, so a test pick was pasted (not sent) into the
  user's real `claude` prompt in the test space.

## Phase 4 outcome (2026-12-03)
- CSS only (`views.css`, `chat.css`): panels and cards radius 12 with a soft accent ring when focused / selected,
  44px panel heads, roomier views, sections and lists on the shared radius tokens; inbox side and machines form on a
  hairline; settings nav 220px; Changes rows with hover / selected tokens. Chat: agent answers in the serif at 15.5px
  / 1.65 (code stays mono), user messages in a warm grey bubble, 760px column, head on the canvas colour.
- Checks run: build; screenshots of a second Electron window: Changes in the side panel (warm light), Inbox (warm dark).
  Not looked at: Chat (no chat session in the test daemon), Agent tree, Machines, Files editor.

## Phase 5 outcome (2026-12-04)
- Found and fixed: the phase 3 `.tabs-strip` wrapper broke the phone rules that hide tabs on the terminal screen
  (`.tabs > .tab`); on phones the strip is `display: contents` and the rules also match `.tabs-strip > …`.
- Checks run: build; second Electron window at 400x820 (phone home and terminal screen: no tabs shown on the terminal
  screen, + kept at 44px), at 900x760 (tablet: top bar buttons on screen, side panel not used, full-page views).
  The order of the phone terminal header (+ left, back after the dots) comes from older `order` rules, not compared
  with an old build. Not run: a real phone, iPad Safari, full web vitest.
- GPUI: removed in the meantime by plan 261203-1648 phase 8, so no GPUI tokens to check.
- Docs: changelog (Unreleased > Added), roadmap rows for this plan and the Design Mode plan.
