# Phase 7 - Empty pane "/" quick open, hover card, tab chords

## Context Links
- `drover-desktop/.../picker.rs` (`Kind` list, picker UI), `palette_search.rs` (`search`, `mark_ranges`)
- `drover-desktop/.../keymap.rs` (`next_tab`, `previous_tab` commands, user keymap file), `actions.rs`
- Daemon `chat.files` (ranked project files, `chat/file_search.rs`: git ls-files + walk), `search.query`

## Overview
Priority P2. Status: code done, tests pass (pure logic); visual/interactive NOT verified. Behind the flag.

## Key Insights
- Verified: a picker with fuzzy search already exists -> "/" opens a new picker kind, no new widget.
- Verified: `chat.files` ranks project files but needs a `chat` param. So phase 3 adds a thin `files.find` RPC
  (space, query, limit) reusing `file_search::list_files` + `rank_files` (DRY); it ships in the same core tag, so
  desktop needs only one tag bump.
- Verified: keymap has named commands; add new names, user overrides keep working.

## Requirements
- Empty group (from `layout.split_empty` or last tab closed in root) shows a hint "Press / to open an agent or file".
  "/" with focus in it opens picker: agents of the space (+ "New terminal"), then files (`files.find`).
  Enter: agent -> `layout.move` its tab into this group; file -> `layout.open kind=file group=this`.
- Hover card on a tab chip (after 400 ms, instant when moving to a neighbour chip): full title, kind icon, program
  (pane command / agent kind / file path / URL), state.
- Chords (Linux/Windows; macOS Cmd variants):
  `Ctrl+Shift+]` / `[` next/prev tab all kinds (tree order across groups) -> `layout.focus`;
  `Ctrl+Alt+]` / `[` same kind; `Ctrl+Tab` previous recent (client MRU list per space, not persisted).
  Existing `next_tab`/`previous_tab` map to the all-kinds behaviour when the flag is on.
- Check conflicts: terminal apps get `Ctrl+Tab`/`Ctrl+Shift+]` today? Document; user can remap.

## Architecture
```
"/" in empty group ─> picker Kind::QuickOpen{group} ─ sources: agents(store) + files.find ─> Enter ─> layout.move|open
chip hover ─> hover_card state {item, since} ─> overlay
chord ─> keymap Cmd::{NextTabAll, PrevTabAll, NextTabSame, PrevTabSame, RecentTab} ─> group_tree_ops::step (core)
```

## Related Code Files
- herd: none here (`files.find` is built in phase 3)
- Create: `src/quick_open.rs`, `src/tab_hover_card.rs`
- Modify: `picker.rs` (kind), `keymap.rs` (commands + defaults), `actions.rs` (dispatch), `group_view.rs` (empty hint)

## Implementation Steps
1. (none: `files.find` comes from phase 3.)
2. Picker kind + sources + Enter actions.
3. MRU list in app (push on focus change, cap 20); `step` from core for next/prev.
4. Hover card overlay with delay timer (reuse existing toast/timer pattern if any).
5. Keymap defaults + Shortcuts screen lists them (verified entries() feeds it).

## Todo List
- [x] quick open picker (`quick_open.rs`, `Kind::QuickOpen`, "/" in an empty group, palette command `quick_open`)
- [x] hover card (`tab_hover_card.rs`, 400 ms, instant within 300 ms of a card going away)
- [x] chords + MRU + keymap defaults (`tab_nav.rs`; 6 new keymap ids; Shortcuts screen lists them)
- [x] tests: MRU order and cap, step target (all / same kind, wrap), picker row order, chord defaults, keymap ids, hover timing

## Result notes
- Verified (ran, capped): `cargo test -p drover-desktop-native` 207 passed (21 new/related: tab_nav 8, tab_hover_card 5, quick_open 4, keymap 4).
  `cargo check --tests` clean for the new files. Not run: release build, GUI.
- New files: `tab_nav.rs` (MRU, `default_cmd`, `step_group_tab`, `recent_tab`), `tab_hover_card.rs`, `quick_open.rs` + 3 `*_tests.rs`.
  Edited: `picker.rs` (kind, 6 Cmd variants, rows, Enter), `keymap.rs` (6 ids), `keys.rs` (chords, "/", SHORTCUTS +4, `step_tab` -> groups),
  `group_bar.rs` (hover wrapper), `group_view.rs` (hint text), `main.rs`, `workspace_app.rs` (field `nav`, 3 one-line hooks).
- Keymap ids: `next_tab_all`, `previous_tab_all`, `next_tab_same_kind`, `previous_tab_same_kind`, `recent_tab`, `quick_open`.
  User `[desktop_keys]` overrides are checked before the defaults (unchanged order in `shortcut`), so they win.
- `next_tab` / `previous_tab` (and Ctrl+PageUp/Down) call `step_tab`, which goes across groups (all kinds) when groups are on.
- Step: core `SpaceLayout::step` on a clone; terminal target -> `select_tab` (sends `layout.focus`), doc target -> `layout.focus` RPC.
- MRU: filled each tick from the focused group's shown tab (so clicks, chords and other windows all count); per space, cap 20, not saved.
- Quick open: agents = non-shell panes of the space whose tab is not already in the group; Enter -> `layout.move` (+ `select_tab`);
  "New terminal" -> `new_tab_in_group`; file -> `layout.open kind=file group=<this>`. `files.find` runs on each keystroke (limit 30);
  a late reply for older text is dropped. No client cache yet.
- Hover card: wrapper div with `on_hover` around each chip; card drawn under the chip from its tracked bounds; hidden during a tab drag.
- The "/" only fires when the focused group is empty AND the terminal focus handle has focus (so typing "/" in fields is safe).

## Default chords that can collide with terminal programs
Only active when tab groups are on (flag + local space); with the flag off everything reaches the terminal as before.
- `Ctrl+Tab`: becomes "previous recent tab" (was next tab). Some TUIs / tmux setups / vim plugins bind it for buffer or window cycling.
- `Ctrl+Shift+]` / `Ctrl+Shift+[`: terminals send nothing standard for these; some tmux / vim maps use them. Low risk.
- `Ctrl+Alt+]` / `Ctrl+Alt+[`: `Ctrl+[` is Escape and `Ctrl+]` is the telnet / vim tag-jump byte; with Alt added, readline and emacs
  can treat them as meta chords (Alt+Ctrl+] = character search in readline). Higher risk: remap via `[desktop_keys]` if used.
- macOS: Cmd variants (`Cmd+Shift+]` etc.) do not clash with terminal bytes; `Ctrl+Tab` as above.
- `/` (no modifier) is only taken in an EMPTY group, where no terminal exists to receive it.
- Layout note: the shifted key may arrive as `}` / `{` on some layouts; both are accepted for the Shift chords.
  `Ctrl+Alt+]` on layouts where `]` needs AltGr (many EU layouts) may not work: remap.
- Not verified on real keyboards (only the pure chord table is tested).

## Success Criteria
- `cargo test -p drover-desktop-native quick_open` and `... keymap` (capped, one at a time).
- Manual (not run yet): split empty, press "/", type part of a file name, Enter -> file tab opens there.

## Risk Assessment
- Key conflicts with terminal programs (Ctrl+Tab in some TUIs) -> only when flag on; remappable.
- Huge repos: `list_files` cost per query -> cache list per space for 30 s in daemon or client.

## Security Considerations
- `files.find` limited to the space root (same check as `files.list`).

## Next Steps
Phase 8 browser tab.

## Not verified
Any visual / interactive behaviour (hover timing on screen, picker look, chords on a real keyboard/OS), a real `files.find`, `layout.move`, `layout.open`, `layout.focus` round trip against a running daemon, macOS Cmd variants.
