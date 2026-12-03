# Phase 2 - Daemon state, persistence, compatibility

## Context Links
- `rust/crates/drover-daemon/src/manager.rs` (`Manager`, `snapshot()`, `changed()`), `persistence.rs`, `state_store.rs`
- `src/drover/core/session_persistence.py`, `src/drover/core/session_manager.py` (Python fallback daemon)
- `src/drover/tui/split_layout_view.py` (reads `tab.layout` only)
- Phase 1 types

## Overview
Priority P1. Status: done (2026-12-02): 5 Rust tests (123 daemon total) + 3 pytest pass. Daemon keeps one `SpaceLayout` per space, sends it, saves it. No new RPC yet.

## Key Insights
- Verified: Rust `load_previous` rebuilds tabs from a "slim" copy and both daemons rebuild session.json from scratch on
  save -> an unknown top-level key is DROPPED on save. So the Python daemon must pass `space_layouts` through, or a
  Python fallback run wipes everyone's layouts.
- Verified: `state_store.rs` backs up files with `version > 1`. Keeping `version: 1` (additive key) avoids needless backups.
- Verified: proto `Snapshot` is `#[serde(default)]` without `deny_unknown_fields` -> older GPUI ignores the new key.
- Verified: TUI only reads `tabs[].layout`; unaffected.
- `manager.rs` is 282 lines already: put the new code in its own module.

## Requirements
- Snapshot gains `"space_layouts": {space_id: SpaceLayout}`, always reconciled (phase 1) against the space's tabs.
- session.json gains the same key. Load: parse per entry; bad entry or `v > 1` -> skip (log once) -> reconcile
  synthesizes the default. Missing key (every existing session) -> default = migration.
- Space removed -> entry removed. `bump_id_counter` includes group + doc ids.
- Python daemon: read raw `space_layouts`, write it back unchanged (no reconcile, no RPC).

## Architecture
```
any mutation (tab.create, pane exit, web/TUI action) ─> Manager.changed()
snapshot()/serialize() ─> space_layouts::reconciled(m) ─> JSON   (pure reconcile, cheap, no stored drift)
layout.* RPC (phase 3) ─> reconcile stored entry first, then op, then changed()
```

## Related Code Files
- Create: `rust/crates/drover-daemon/src/space_layouts.rs` (field helpers: `reconciled(m)`, `entry_mut(m, space)`, load/save glue)
- Modify: `manager.rs` (field `space_layouts: HashMap<String, SpaceLayout>`, add key in `snapshot()`, drop on space remove)
- Modify: `persistence.rs` (serialize + load_previous key, id bump)
- Modify: `src/drover/core/session_persistence.py` (+ `session_manager.py` attribute) passthrough
- Tests: `rust/crates/drover-daemon/src/space_layouts_tests.rs`; `tests/test_session_space_layouts_passthrough.py`

## Implementation Steps
1. `space_layouts.rs`: `reconciled(&Manager) -> Map` builds per space from `m.tabs` order; `entry_mut` reconciles in place.
2. Hook snapshot + serialize; remove entry where `spaces.shift_remove` is called (manager.rs:118).
3. load_previous: after tabs are restored and pruned, read key, keep valid entries, bump counter with their ids.
4. Python: `SessionManager.space_layouts_raw: dict = {}`; load stores `data.get("space_layouts", {})`; serialize writes it.
5. Fixture test: a real v1 session.json (copy shape from existing tests) loads, snapshot shows one group per space with
   all its tabs in order; save -> load round trip equal; entry with `v: 2` ignored without crash.

## Todo List
- [x] space_layouts.rs + Manager field + snapshot key
- [x] persistence serialize/load + id bump
- [x] remove entry with space
- [x] Python passthrough + pytest
- [x] Rust tests (migration, round trip, bad entry, unknown version)

## Success Criteria
- `cargo test -p drover-daemon space_layouts` passes (capped, alone).
- `pytest tests/test_session_space_layouts_passthrough.py tests/test_split_layout_tree.py -q` passes (one run).
- Manual: old GPUI v0.2.26 + new daemon still shows tabs (not run until implemented).

## Risk Assessment
- Older daemon versions (before this change) still drop the key on save -> layouts reset to default (no data loss of
  tabs/panes). Acceptable; documented in changelog.
- Reconcile on every snapshot: O(tabs) per space, tiny.

## Security Considerations
- Same session file, same permissions. Caps from phase 1 bound file growth.

## Next Steps
Phase 3 adds the RPCs that change entries.

## Findings for phase 3 (2026-12-02)
- Stored entries live in `Manager.space_layouts: Mutex<HashMap>` (interior mutability, because `snapshot()` and `serialize()`
  take `&Manager`). `reconciled()` repairs and stores back on every read, so migrated group ids are stable.
- Remote machines: `remote/ids.rs` prefixes only keys in `ID_KEYS`. In `space_layouts`, group ids (`group`), `tabs`
  entries, `focused` (already listed) and the map keys are NOT prefixed for a hub view. Phase 3 must handle this
  (or the desktop must not show group trees for remote machines until it does).
- Test run needs a workspace without the untracked `rust/crates/drover-desktop/` leftover (no Cargo.toml).
