# Phase 6 - Diff and file tabs inside groups

## Context Links
- `drover-desktop/.../views/changes/main_panel.rs` (`diff_view(rows, family)`), `views/changes/mod.rs` (refresh flow)
- `drover-desktop/.../views/files/content.rs` (`text_view(lines, family)`)
- `rust/crates/drover-proto/src/changes.rs` (diff parse to numbered rows), daemon `worktree.diff`, `files.read`

## Overview
Priority P2. Status: code done 2026-12-02 (compiles, 188 unit tests pass incl. 10 `doc_tabs`); NOT visually checked, no real RPC round trip run. Behind the flag.

## Key Insights
- Verified: `diff_view` and `text_view` are pure renderers taking `Arc<Vec<..>>` -> reusable as tab bodies.
- Verified: the Changes view keeps ONE current file in app state; doc tabs need their own data -> small cache keyed
  by doc id, filled by RPC, dropped when the tab closes.
- Verified: `worktree.diff` (path, base, file) and `files.read` (space|pane, path) already check the space root.

## Requirements
- `diff` doc: props `{path, base, file}` -> rows via `worktree.diff` + proto parse; refresh button + refresh when the
  space's `dirty` count changes (snapshot field, verified in wire `Space`).
- `file` doc: props `{path}` (relative to space) -> `files.read` -> `text_view`; read-only; "Open in Files" button
  for editing (existing view).
- Openers: Changes view file row context menu "Open in split right" / "Open as tab"; Files tree same; both call
  `layout.open` with `split` or focused group.
- Loading / error card inside the tab body (file gone, not a repo).

## Architecture
```
group body (doc d9) ─ doc_cache[d9]? ─ hit ─> diff_view / text_view
                                   └ miss ─> rpc worktree.diff | files.read ─> parse ─> cache ─> notify
```

## Related Code Files
- Create: `src/doc_tabs.rs` (cache, fetch, body render per kind, unsupported-kind card)
- Modify: `group_view.rs` (call doc body), `views/changes/main_panel.rs` + `views/files/tree.rs` (menu entries),
  `context_menu.rs`

## Implementation Steps
1. `DocCache { entries: HashMap<String, DocState> }` on app; `DocState::{Loading, Diff(rows), Text(lines), Error(msg)}`.
2. Fetch on first render of an active doc tab; invalidate on refresh or dirty change.
3. Render by kind; unknown kind -> "Not supported in this version" card (forward compat for `pr`).
4. Menu entries -> `layout.open`.
5. Tests: cache invalidation logic, props -> RPC params mapping (pure fns).

## Todo List
- [x] doc_tabs.rs cache + fetch + render (split into doc_tabs.rs logic, doc_tabs_view.rs render, doc_tabs_tests.rs)
- [x] openers in Changes and Files (right-click row menu: "Open in split right" / "Open as tab")
- [x] unsupported-kind card
- [x] tests (pure: path safety, props -> RPC, cache key, reply parsing, shown docs, open params)

## Result notes
- Verified (ran, capped): `cargo test -p drover-desktop-native doc_tabs` 10 passed; whole crate 188 passed; `cargo check --tests` clean.
- Diff props are `{path (file, relative to the space), base}`; the fetch runs `worktree.diff` in the space's folder. So the
  Changes menu only appears when the shown worktree IS the space folder. File paths from the Files tree are made
  relative to the space (`to_space_path`); a pane folder outside the space gets no menu.
- Refresh: tick re-reads a shown doc when its path/base or the space `dirty` count changes, and on the Refresh button
  (cache entry dropped). Old content stays visible while it re-reads. Cache of a closed tab is dropped.
- Size: `files.read` caps at 1 MB (daemon), `worktree.diff` at 400 KB (daemon); rows are drawn through uniform_list. Binary/error -> note card.
- "Open in Files" on a file tab uses `open_in_files`. Browser tabs still the phase-8 stub.
- Not verified: any visual/interactive behaviour, real layout.open / files.read / worktree.diff round trip.

## Success Criteria
- `cargo test -p drover-desktop-native doc_tabs` (capped, alone).
- Manual (not run yet): diff beside an agent terminal updates after the agent edits the file.

## Risk Assessment
- Big diffs: `worktree.diff` already capped? Not verified -> check in implementation; cap rows rendered (virtual list
  reuse from Changes view).

## Security Considerations
- Paths only relative; daemon checks root. No write path added.

## Next Steps
Phase 7 (quick open, hover, chords).
