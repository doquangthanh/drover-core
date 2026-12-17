# Phase 6: Port GPUI-only features to React

Status: done (code, uncommitted). Priority: high (needed before GPUI can go).

## Context
- `herd/design/features.json`: rows with web != done (tab-groups, doc-tabs, quick-open-empty-pane, tab-chords,
  browser-tab) and native-only settings (terminal font, UI zoom, plugins).
- Plan `261202-1100-orca-style-split-panes`: phases 1-3 (core model, daemon state, `layout.*` RPC) are done and
  client-neutral; phases 4-9 target GPUI -> re-target to React.

## Requirements
- Tab groups in React on top of `layout.*` RPC: group render + dividers, tab drag-drop + edge split, diff and file
  tabs in groups, quick open in an empty group, chords, browser tab inside a group (uses phase 4 views in Electron).
- Settings parity: terminal font, UI zoom (Electron `webFrame` zoom), plugins if still used.
- Update the split-panes plan: phases 4-9 marked "moved to Electron plan phase 6".

## Steps
1. List every `features.json` row with native done and web not done; confirm list with the user.
2. Port one feature at a time, each with vitest for its pure logic; one full `tsc` per feature batch.

## Success criteria
- Every `features.json` row has web = done (or a recorded decision to drop it).

## Risks
- Largest phase (guess 2-3 weeks). Keep the GPUI window usable until phase 8.

## Decisions (user, 2026-12-03)
- Gap list (features.json, web != done): tab-groups, doc-tabs, quick-open-empty-pane, tab-chords, browser-tab. No
  settings rows are missing (terminal font is already in web).
- Work in batches with a report after each: 1 tab groups; 2 doc tabs; 3 quick open + chords; 4 browser tab in a group.
- Web tab groups are behind a per-device setting, off by default. When on, the top tab strip is hidden.

## Batch 1 outcome (2026-12-03): tab groups
- drover-web `workspace/`: `group-tree.ts` (types, `readSpaceLayout`, `dropZone`, `dropAction`; tested),
  `group-workspace.tsx` (tree, dividers -> `layout.set_ratio`, drop layer shown only while a tab is dragged),
  `group-tab-bar.tsx` (click -> `layout.focus` + select terminal, drag, drop on a tab -> `layout.move` index, + ->
  `tab.create` in that group), `group-actions.ts`, `group-drag-store.ts`, `use-space-layout.ts`, `tab-layer.tsx`
  (moved out of `workspace.tsx`, shared); `core/tab-groups-pref.ts`; toggle in Settings > Appearance; top strip hidden.
- A terminal tab selected elsewhere (sidebar, keys) becomes active in its group and focuses it.
- Remote-machine spaces keep the old layout (their layouts are not in the local state).
- Doc tabs (diff/file/browser) show a placeholder until batch 2.
- Checks run: `group-tree.test.ts` 4/4, web `tsc --noEmit` exit 0, build, `check-parity.mjs` ok; live in Electron with a
  test daemon: one group of 4 tabs, top strip hidden; drag to right edge -> 2 groups; drop in center -> moved;
  drag to bottom -> 3 groups; real mouse drag on the divider -> widths 570/570 -> 374/766, ratio 0.33 saved in the
  daemon; tab click activates; terminals fit their group; + opens a terminal in that group; setting off -> old strip.
- Not run: full web vitest; real (OS) drag and drop with the mouse (events were dispatched in the page); phone and
  tablet layouts with groups on; a space on a remote machine; Tauri/WebKitGTK window.
- Known limit: switching spaces with groups on remounts terminals (the plain workspace keeps recent tabs warm).

## Batch 2 outcome (2026-12-03): diff and file tabs
- drover-web `workspace/`: `doc-tabs-logic.ts` (`safeRel`, `openParams` = GPUI's props `{path}` / `{path, base}` and
  titles, `fetchPlan` -> `files.read` / `worktree.diff`, `fileBody`; tested), `doc-tab-view.tsx` (read-only text with
  line numbers or `DiffView`; re-read on props / space dirty count / Refresh; "Open in Files"; unknown kinds get a
  "not supported" card, browser a placeholder until batch 4), `doc-tab-menu.ts`. Right-click menus on Files rows
  (`file-tree-row.tsx`, `file-tree.tsx`) and Changes rows (`changes-desktop.tsx`; only for the space's own folder,
  because a doc tab has no worktree path).
- Bug found live and fixed: on load or space switch the UI picks the space's first tab, and the sync effect turned that
  into `layout.focus`, replacing a group's active doc tab. Now, on entering a space, the UI follows the saved layout.
- Checks run: `doc-tabs-logic.test.ts` 4/4, `group-tree.test.ts` 4/4, web `tsc --noEmit` exit 0, build; live in Electron
  (test daemon, git repo with one change): menus absent with groups off; Files row -> file tab in the focused group
  (lines + numbers); Changes row -> diff tab in a new right group (`-Pay now` / `+Pay today`, "vs main"); Refresh
  after an edit shows the new first line; closing the diff tab collapses its group; active doc tab kept after reload;
  "Open in Files" selects the file.
- Seen once, not reproduced: an extra terminal tab (`shell-6`) appeared during a reload run. The test daemon was also
  running a resumed `claude` pane, so the cause is unknown.
- Not run: phone/tablet (the Changes phone layout has no menu); remote spaces; big files; full web vitest.

## Batch 3 outcome (2026-12-03): quick open in an empty group, tab chords
- herd: `SpaceLayout::close_group` (drover-core) + RPC `layout.close_group` (only an empty group, never the only one).
  Needed because an empty group made by "split empty" is kept on purpose and had no way to go away.
- drover-web `workspace/`: `group-nav-logic.ts` (`currentItem`, `stepTarget` = core `step`, recent list, `quickRows`,
  `quickAgents`; tested), `group-nav.ts` (actions `nextTabAll`, `prevTabAll`, `nextTabSame`, `prevTabSame`,
  `recentTab`, `quickOpen`, `quickOpenKey`; recent list per space in this window), `quick-open-panel.tsx` (agents of
  the space -> `layout.move` here, New terminal, files from `files.find` -> file tab here; arrows, Enter, Esc; Close
  group). Group bar: ⊞ = `layout.split_empty` right. `core/keys.ts`: chords only while tab groups are on (Ctrl+Tab
  falls back to next tab when the space has no layout); "Tab groups" section in the shortcuts sheet; `/` outside
  fields and terminals; palette entries.
- Checks run: core `group_tree` 23/23 and daemon `space_layout` 12/12 (capped cargo test), web `group-nav-logic` 4/4,
  `keys.test` 12/12 (new chord test), `overlays-logic` (palette hints match the sheet), web `tsc` exit 0, build;
  live in Electron with real key events: ⊞ -> empty focused group with its field focused; "two" + Enter -> file tab
  there; Ctrl+Shift+] / Ctrl+Tab / Ctrl+Shift+[ / Ctrl+Alt+[ moved the front tab as expected; Esc then `/` focused
  the field without typing "/"; "term" + Enter -> new terminal tab there; Close group -> 6 -> 5 groups.
- Found: the test daemon ran a real `claude` pane that someone used through the visible test window (a "hi" prompt
  that was not sent by the test). The unexplained `shell-6` of batch 2 was probably made the same way. The test
  config now has `resume_on_start = false`.
- Not run: moving an agent from quick open (the only agent was that real session); `[web_keys]` remapping of the new
  actions; phone/tablet; macOS Cmd keys; full web vitest.
- Seen, not changed: the daemon can give two tabs the same name (`shell-2`).

## Batch 4 (2026-12-03): browser tab in a group
- drover-web `workspace/`: `browser-tab-logic.ts` (`normalizeUrl`, `urlFromQuery`, `browserOpenParams` = GPUI rules;
  tested), `browser-tab-view.tsx` (Electron: real page keyed by the item id, back / forward / reload, address,
  "Design Mode" opens the Browser view on that page, "Open in browser"; page closed when its tab leaves the layout;
  browser / phone: card with "Open in browser" and "Design Mode" for a loopback dev server). Quick open shows
  "Open <url>" first when the text clearly is an address. `DesktopPageFrame` gets `visible` (hidden while another view
  is shown, the workspace stays mounted) and hides while a tab is dragged between groups.
- Checks run: web vitest `src/workspace/` + `browser-logic` 39/39, `tsc` exit 0, build. Live: "localhost:47123" in quick
  open -> "Open http://localhost:47123" row -> Enter -> browser tab in that group, its Electron page loaded with the
  picker. With six groups the group was 75 px wide; after merging groups its frame was 766x337.
- Stopped the live run: the test window was being used by hand at the same time (Browser view with a pick and a note
  typed), so later readings may mix both. Not verified yet: page shown on screen inside the group, hidden on other
  views, back / forward, closing the tab closes the page, the card in a normal browser.
- Finished after the window was free again: page shown inside the group on screen (window capture), 766x337 = its
  frame; link click -> address `/two.html`, Back / Forward work and their buttons follow; Files view -> page hidden,
  back -> visible; closing the tab closes its Electron page (the Browser view's own page stays).
- Also seen in the same window: a Design Mode pick with extras sent to a real agent arrived complete (console error,
  failed request, the note), so phase 5's send path works end to end.
- Not run: the card in a normal browser; phone; full web vitest.
