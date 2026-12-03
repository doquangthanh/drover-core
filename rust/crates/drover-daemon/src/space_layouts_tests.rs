use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::sync::Notify;

use super::*;
use crate::event_hub::EventHub;
use crate::settings::Settings;

pub(crate) fn manager() -> Manager {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("drover-sl-test-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let shared = Manager::new(Arc::new(Mutex::new(Settings::load(dir))), Arc::new(EventHub::default()), vec![], Arc::new(Notify::new()));
    let Ok(m) = Arc::try_unwrap(shared) else { panic!("manager is shared") };
    m.into_inner().unwrap()
}

/// One space with two tabs.
pub(crate) fn with_tabs() -> (Manager, String, Vec<String>) {
    let mut m = manager();
    let sid = m.add_space("/tmp");
    let tabs = vec![m.create_tab(&sid, "a"), m.create_tab(&sid, "b")];
    (m, sid, tabs)
}

fn group_tabs(layout: &Value) -> Vec<String> {
    let l: SpaceLayout = serde_json::from_value(layout.clone()).unwrap();
    l.all_items_in_order()
}

#[test]
fn old_session_without_the_key_migrates_to_one_group_with_stable_ids() {
    let (m, sid, tabs) = with_tabs();
    load(&m, json!({"version": 1, "spaces": [], "tabs": []}).as_object().unwrap());
    let first = m.snapshot()["space_layouts"][&sid].clone();
    assert_eq!(group_tabs(&first), tabs);
    assert_eq!(m.snapshot()["space_layouts"][&sid], first, "group ids must not change between snapshots");
}

#[test]
fn a_new_tab_lands_in_the_focused_group() {
    let (mut m, sid, _) = with_tabs();
    let before = m.snapshot()["space_layouts"][&sid].clone();
    let t3 = m.create_tab(&sid, "c");
    let after = m.snapshot()["space_layouts"][&sid].clone();
    assert_eq!(after["focused"], before["focused"]);
    assert_eq!(group_tabs(&after).last(), Some(&t3));
}

#[test]
fn saved_layout_round_trips_through_session_data() {
    let (m, sid, tabs) = with_tabs();
    let g = {
        let snap = m.snapshot();
        serde_json::from_value::<SpaceLayout>(snap["space_layouts"][&sid].clone()).unwrap().focused
    };
    m.space_layouts.lock().unwrap().get_mut(&sid).unwrap().split_to(&tabs[1], &g, drover_core::group_tree::Dir::Row).unwrap();
    let saved = crate::persistence::serialize(&m);
    let mut m2 = manager();
    m2.spaces = m.spaces.clone();
    m2.tabs = m.tabs.clone();
    let ids = load(&m2, saved.as_object().unwrap());
    assert!(ids.contains(&tabs[1]) && ids.contains(&g));
    assert_eq!(m2.snapshot()["space_layouts"][&sid], saved["space_layouts"][&sid]);
    assert_eq!(saved["version"], 1);
}

#[test]
fn bad_entry_and_newer_version_are_skipped() {
    let (m, sid, tabs) = with_tabs();
    let g = json!({"group": "g9", "tabs": ["t999"]});
    let data = json!({"space_layouts": {sid.clone(): {"v": 2, "focused": "g9", "root": g}, "s_other": {"junk": 1}}});
    assert!(load(&m, data.as_object().unwrap()).is_empty());
    assert_eq!(group_tabs(&m.snapshot()["space_layouts"][&sid]), tabs);
}

#[test]
fn entry_of_a_removed_space_is_dropped() {
    let (mut m, sid, _) = with_tabs();
    m.snapshot();
    assert!(m.space_layouts.lock().unwrap().contains_key(&sid));
    m.remove_space(&sid);
    assert!(m.snapshot()["space_layouts"].as_object().unwrap().is_empty());
    assert!(m.space_layouts.lock().unwrap().is_empty());
}
