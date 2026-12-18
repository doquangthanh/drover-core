---
title: "Drover UI redesign in the style of Orca"
status: pending (waiting for user approval)
created: 2026-12-15
repos: drover-web (frontend), herd (design/tokens.json)
replaces: 261203-2100-ui-redesign-claude-desktop-style (its foundations are kept)
---

# UI redesign: Orca style

User (2026-12-15): "make the Drover UI like the Orca app". Choices: Orca replaces the Claude Desktop direction
(keep its foundations: fonts, token pipeline, side panel code); scope = look + layout.
Not copied: Orca's name, logo, icons or other assets. Only the general style and layout.

## What Orca looks like (read from a screenshot of Orca 1.4.309 on this machine)
- Neutral dark grey, no warm tint: rail + sidebar + status bar `#2A2A2A`, main canvas `#161616`,
  editor `#1E1E1E`, composer `#1F1F1F`, search field `#343434`, selected row `#3F3F3F`, dividers `#3D3D42`.
- Narrow icon rail on the far left (views at the top, settings at the bottom).
- Sidebar (~280px): Search field, then **Projects** = repo header (icon + name) -> worktree rows (branch, status
  icons, age, PR badge) -> agent rows nested under each worktree (status dot, agent icon, title, model, age),
  with an "N agents" group that folds. The selected worktree is a card with a hairline border.
- Centre and right: tab groups side by side (agent chat on the left, file/diff tabs on the right), compact tabs
  with close and "+". Under the composer: machine · repo · branch. Thin status bar at the bottom.
- Sans UI font around 13px, mono for code; no serif headings; dense rows.

## Phases (a report after each)
| # | Phase | Status |
|---|-------|--------|
| 1 | Theme: `orca-dark` (+ `orca-light`) in tokens.json, default for "auto"; drop serif headings; denser type scale and rows | pending |
| 2 | Icon rail: move Inbox / Chats / Runs / Machines / Settings and the view switcher into a left rail | pending |
| 3 | Sidebar: Search + Projects tree (repo -> worktree -> agents) replacing the two halves Spaces / Agents | pending |
| 4 | Workspace: Orca-style group tab bar and splits (group workspace already exists); Files / Changes open as group tabs | pending |
| 5 | Status bar, composer context line, phone/tablet check, GPUI tokens regenerate, docs, screenshots | pending |

## Files (main ones)
- herd: `design/tokens.json` -> `node design/gen-tokens.mjs` (generated files committed together).
- drover-web `frontend/src/`: `styles/{base,sidebar,workspace,overlays}.css`, `shell/sidebar*.tsx`,
  new `shell/icon-rail.tsx`, `shell/status-bar.tsx`, `workspace/group-tab-bar.tsx`, `shell/side-panel*.ts(x)`.

## Rules
- Colours only through tokens.json + generator. The nine old themes and warm light/dark stay selectable.
- Each phase: web tsc, the touched vitest files, build (capped, one at a time), a screenshot of the Electron window
  next to the Orca screenshot.
- Nothing committed without asking. The Claude Desktop redesign is still uncommitted: this work builds on it.

## Open questions
1. Orca light theme: not seen (only dark checked). Make our own `orca-light` in the same neutral style, or dark only?
2. Right side panel (Browser/Design, Changes, Files): Orca has no separate panel, everything is a tab in a group.
   Proposal: Changes and Files become group tabs; Browser/Design keeps the panel (needs WebContentsView sizing).
