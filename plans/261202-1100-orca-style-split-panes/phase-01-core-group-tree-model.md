# Phase 1 - Core group tree model + reconcile (drover-core)

## Context Links
- `rust/crates/drover-core/src/layout_tree.rs` (+ `layout_tree_tests.rs`): inner pane tree, kept as is
- `rust/crates/drover-core/src/workspace_models.rs`: `Tab`, `new_id`, `bump_id_counter`
- Orca: https://orca.dev/docs/model/tabs-panes-splits

## Overview
Priority P1 (everything builds on it). Status: done (2026-12-02), 22 new tests + 126 total pass in drover-core. Pure data + functions, no I/O, no daemon change.

## Key Insights
- Today: Space > Tab > `layout` (binary tree, leaf `{"pane": "%3"}`). That inner tree already IS Orca's "terminal tab
  split inside the tab". So we add an OUTER tree per space, leaves = tab groups. No change to `Node`.
- `Node` is `#[serde(untagged)]`; a new leaf shape in it would break every old client's snapshot parse. Hence a
  separate type and a separate JSON key (phase 2).
- `bump_id_counter` reads only digits, so new prefixes `g` (group) and `d` (doc) share the one counter safely.

## Requirements
- Functional: types + ops: open item, move item (reorder / other group), split item to an edge of a group (new
  group), close item (collapse empty non-root group), set ratio by path, focus group/item, next/prev item
  (all kinds / same kind), reconcile with the space's tabs.
- Non-functional: files < 200 lines; JSON shapes documented in module doc; deterministic, no clock.

## Architecture
JSON (one entry per space):
```
{"v": 1, "focused": "g7",
 "root": {"split": "row"|"col", "ratio": 0.6, "a": <gnode>, "b": <gnode>}   // or a group leaf:
         {"group": "g7", "tabs": ["t3", "d9"], "active": "t3"},
 "items": {"d9": {"kind": "diff", "title": "main.rs", "props": {"path": "...", "base": "main", "file": "src/main.rs"}}}}
```
- A `tabs` entry starting with a Drover tab id (present in `Manager.tabs`) is a terminal tab; others must be in `items`.
- `kind`: `diff | file | browser` now; unknown kinds kept and round-tripped (future `pr`), rendered as "unsupported".
- `reconcile(layout: Option<SpaceLayout>, tab_ids: &[String]) -> SpaceLayout`:
  1. None -> one group with all tab ids (this is the migration of every saved v1 session).
  2. Drop refs to gone tabs and to missing items; drop items no group refers to.
  3. Collapse a group only if it lost refs in this pass and is now empty and not the root (explicit empty
     groups from "split empty" survive, needed by phase 7's "/").
  4. Append tab ids not in any group to the focused group (falls back to first group).
  5. Fix `active` (must be in `tabs`, else first) and `focused` (must exist, else first group).

## Related Code Files
- Create: `rust/crates/drover-core/src/group_tree.rs` (types, serde, reconcile, walk helpers)
- Create: `rust/crates/drover-core/src/group_tree_ops.rs` (open/move/split/close/ratio/focus/next-prev)
- Create: `rust/crates/drover-core/src/group_tree_tests.rs`, `group_tree_ops_tests.rs`
- Modify: `rust/crates/drover-core/src/lib.rs` (pub mod)

## Implementation Steps
1. Types: `GNode::{Group{group, tabs: Vec<String>, active: Option<String>}, Split{split: Dir, ratio, a, b}}`
   (untagged, reuse `layout_tree::Dir`), `Item{kind, title, props: Map}`, `SpaceLayout{v, root, focused, items}`.
2. Walk helpers: `groups()`, `group_of(item)`, `path_to_group(id)`, `all_items_in_order()` (tree order, for chords).
3. `reconcile` as above. Pure, takes tab ids in the space's order (IndexMap order = creation order).
4. Ops (each returns `Result<(), String>`, mutate in place):
   `open(item_id, Option<Item>, group)`, `move_item(id, to_group, index)`,
   `split_to(id, target_group, Dir)` (new group placed AFTER target = right/bottom),
   `split_empty(target_group, Dir) -> group id`, `close(id)`, `set_ratio(path, r)` clamp 0.1..=0.9,
   `focus(group, Option<item>)`, `step(from_item, delta, same_kind: bool, kind_of: impl Fn)`.
5. Limits: max 256 items per space; `props` serialized <= 4 KB (reject in `open`).
6. `set_ratio`: small copy of the layout_tree logic over `GNode` (≈15 lines). Accepted duplication: generic
   refactor of `layout_tree` would touch Python parity and every caller (not worth it).

## Todo List
- [x] group_tree.rs types + serde shape test (exact JSON)
- [x] reconcile + tests (migration, gone tab, new tab, empty-group rules, bad active/focused)
- [x] ops + tests (reorder, move, split right/down nesting, close collapse, ratio clamp, step all/same kind, wrap)
- [x] lib.rs export

## Success Criteria
- `cargo test -p drover-core group_tree` passes (run ONE at a time, capped):
  `systemd-run --user --scope -p MemoryMax=3G -p MemorySwapMax=0 -p CPUQuota=200% nice -n 19 ionice -c3 cargo test -p drover-core group_tree`
- Existing `layout_tree` tests untouched and still pass.

## Risk Assessment
- Untagged enum ambiguity: Group and Split have disjoint required keys; test bad JSON rejected.
- Reconcile churn (ids reshuffled each pass) -> must be idempotent: test `reconcile(reconcile(x)) == reconcile(x)`.

## Security Considerations
- Props size + item count caps (session file bloat). No paths are trusted here; read checks stay in daemon RPCs.

## Next Steps
Phase 2 stores and serves it.
