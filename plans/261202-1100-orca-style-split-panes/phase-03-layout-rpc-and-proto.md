# Phase 3 - layout.* RPC (Rust daemon) + drover-proto client types

## Context Links
- `rust/crates/drover-daemon/src/methods/layout.rs`, `methods/workspace.rs` (`tab.set_layout`, `tab.close`), `methods/mod.rs`
- `rust/crates/drover-proto/src/wire.rs` (`Snapshot`), `store.rs` (`tab_view`, `tabs_of`)
- Phase 1 ops, phase 2 storage

## Overview
Priority P1. Status: code done 2026-12-02 (daemon 130 + proto 16 tests pass); tag v0.2.28 waits for user approval. Ends with a core release tag (v0.2.28) that drover-desktop can depend on.

## Key Insights
- Verified: methods are registered with `method!(name, help, params, fn)`; `layout.rs` is 165 lines -> new file.
- Closing a terminal group tab must close the Drover tab (kill its panes): reuse the `tab.close` path, do not copy it.
- Inner terminal splits keep using `pane.split` / `tab.set_layout` (unchanged, verified). Only outer ops are new.

## Requirements
RPCs (all take `space`; all return the new `space_layout` so callers never guess ids):
| Method | Params | Effect |
|---|---|---|
| `layout.open` | space, kind, props, title?, group?, split?: right\|down | add doc tab (diff/file/browser) to group or a new split |
| `layout.move` | space, item, group, index? | reorder or move to other group |
| `layout.split` | space, item, group, direction: right\|down | move item into a new group after `group` |
| `layout.split_empty` | space, group, direction | new empty group (for "/") |
| `layout.close` | space, item | doc: drop; terminal: same as `tab.close` |
| `layout.focus` | space, group, item? | focused group + active tab |
| `layout.set_ratio` | space, path, ratio | outer divider (0.1-0.9) |
| `files.find` | space, query, limit? | ranked project files for "/" quick open (phase 7); reuses `chat/file_search.rs` |
- Validation: kind in known list for `open`; `browser` props.url must be http(s); `file`/`diff` path stays relative.
- proto: `Snapshot.space_layouts: HashMap<String, SpaceLayout>` (reuse drover-core type), `Store::space_layout(space)`
  returning the daemon entry or `reconcile(None, tabs_of(space))` when absent (old/Python daemon) -> DRY.

## Architecture
```
GPUI drag/drop ─ rpc layout.split ─> methods/space_layout.rs ─ entry_mut(space) ─ group_tree_ops ─ changed() ─ ws "state"
```

## Related Code Files
- Create: `rust/crates/drover-daemon/src/methods/space_layout.rs` (+ `space_layout_tests.rs`)
- Modify: `methods/mod.rs` (register), `methods/workspace.rs` (extract `close_tab(m, id)` helper if not already shared)
- Modify: `rust/crates/drover-proto/src/wire.rs`, `store.rs`, `tests.rs`
- Modify: `docs/system-architecture.md` (short "Space layouts" section), `docs/project-changelog.md`

## Implementation Steps
1. Param parsing helpers (reuse `need_str`, `opt_str`, `bad`, `not_found`).
2. One handler per RPC, each: lock manager -> `entry_mut` -> op -> `changed()` -> return entry JSON.
3. `layout.close` terminal branch calls the shared tab-close helper.
4. proto field + `Store::space_layout`; test: snapshot JSON with and without the key.
5. Help text visible in `dr` RPC listing (existing mechanism).
6. Release: changelog entry, tag v0.2.28 via the existing one-command release script (ask user before push/tag).

## Todo List
- [x] methods/space_layout.rs (7 RPCs) + tests through the RPC dispatcher used by other method tests
- [x] shared tab close helper
- [x] `files.find` in `methods/files_git.rs` (space root check like `files.list`) + test
- [x] proto Snapshot field + Store helper + tests
- [x] docs + changelog
- [ ] tag (user approval) - NOT done

## Success Criteria
- `cargo test -p drover-daemon space_layout` then `cargo test -p drover-proto` (capped, one after the other).
- Errors are `bad params` / `not found` codes like other methods (test).

## Risk Assessment
- Race: two windows drag at once -> last write wins on a reconciled tree; never invalid. Fine.
- Python fallback daemon: unknown method error -> client shows toast, keeps synthesized view (phase 4).

## Security Considerations
- Token-protected `/rpc` as today. URL scheme allow-list; no file read here (reads go through `files.read`/
  `worktree.diff`, which already check the space root).

## Next Steps
Desktop bumps to v0.2.28 in phase 4.
