//! Outer pane tree (tab groups) per space: kept reconciled, sent in the snapshot, saved in session.json.
//! The tree itself lives in `drover_core::group_tree`; this is only the daemon glue.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::{Map, Value};

use drover_core::group_tree::{SpaceLayout, groups, reconcile};

use crate::manager::Manager;

pub type Store = Mutex<HashMap<String, SpaceLayout>>;

/// Every space's layout, repaired against its tabs and stored back (so migrated group ids stay stable).
/// Entries of spaces that no longer exist are dropped.
pub fn reconciled(m: &Manager) -> Map<String, Value> {
    let mut store = m.space_layouts.lock().unwrap();
    store.retain(|sid, _| m.spaces.contains_key(sid));
    let mut out = Map::new();
    for sid in m.spaces.keys() {
        let tab_ids: Vec<String> = m.tabs.values().filter(|t| &t.space_id == sid).map(|t| t.id.clone()).collect();
        let next = reconcile(store.remove(sid), &tab_ids);
        out.insert(sid.clone(), serde_json::to_value(&next).unwrap_or_default());
        store.insert(sid.clone(), next);
    }
    out
}

/// Repair the space's layout, run `f` on a copy and keep the copy only when `f` succeeds.
/// Returns the new layout as JSON. The caller calls `m.changed()` after the manager lock is no longer needed.
pub fn edit(m: &Manager, space: &str, f: impl FnOnce(&mut SpaceLayout) -> Result<(), String>) -> Result<Value, EditError> {
    if !m.spaces.contains_key(space) {
        return Err(EditError::NoSpace);
    }
    reconciled(m);
    let mut store = m.space_layouts.lock().unwrap();
    let mut copy = store.get(space).cloned().ok_or(EditError::NoSpace)?;
    f(&mut copy).map_err(EditError::Bad)?;
    let json = serde_json::to_value(&copy).unwrap_or_default();
    store.insert(space.to_string(), copy);
    Ok(json)
}

pub enum EditError {
    NoSpace,
    Bad(String),
}

/// Read `space_layouts` of a session file. A bad entry or a newer `v` is skipped (the default is rebuilt).
/// Returns every id the layouts use, for the id counter.
pub fn load(m: &Manager, data: &Map<String, Value>) -> Vec<String> {
    let mut store = m.space_layouts.lock().unwrap();
    let mut ids = Vec::new();
    for (sid, raw) in data.get("space_layouts").and_then(Value::as_object).into_iter().flatten() {
        if !m.spaces.contains_key(sid) {
            continue;
        }
        match serde_json::from_value::<SpaceLayout>(raw.clone()) {
            Ok(l) if l.v <= 1 => {
                for (g, tabs) in groups(&l.root) {
                    ids.push(g.to_string());
                    ids.extend(tabs.iter().cloned());
                }
                store.insert(sid.clone(), l);
            }
            Ok(l) => crate::log::warn(&format!("space {sid}: layout v{} is newer than this daemon; using the default", l.v)),
            Err(e) => crate::log::warn(&format!("space {sid}: bad layout in session file ({e}); using the default")),
        }
    }
    ids
}

#[cfg(test)]
#[path = "space_layouts_tests.rs"]
pub(crate) mod tests;
