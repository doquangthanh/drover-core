use serde_json::json;

use super::*;

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn group(id: &str, tabs: &[&str]) -> GNode {
    group_leaf(id, ids(tabs))
}

fn layout(root: GNode, focused: &str) -> SpaceLayout {
    SpaceLayout { v: 1, root, focused: focused.into(), items: BTreeMap::new() }
}

fn split(dir: Dir, a: GNode, b: GNode) -> GNode {
    GNode::Split { split: dir, ratio: 0.5, a: Box::new(a), b: Box::new(b) }
}

fn doc(kind: &str) -> Item {
    Item { kind: kind.into(), title: String::new(), props: Map::new() }
}

#[test]
fn json_shape_is_exact() {
    let mut l = layout(split(Dir::Row, group("g_1", &["t1", "d2"]), group("g_3", &["t4"])), "g_1");
    l.items.insert("d2".into(), Item { kind: "diff".into(), title: "main.rs".into(), props: Map::new() });
    assert_eq!(
        serde_json::to_value(&l).unwrap(),
        json!({"v": 1, "focused": "g_1", "items": {"d2": {"kind": "diff", "title": "main.rs", "props": {}}},
               "root": {"split": "row", "ratio": 0.5,
                        "a": {"group": "g_1", "tabs": ["t1", "d2"], "active": "t1"},
                        "b": {"group": "g_3", "tabs": ["t4"], "active": "t4"}}})
    );
}

#[test]
fn json_round_trips_and_unknown_kind_is_kept() {
    let v = json!({"v": 1, "focused": "g_1", "root": {"group": "g_1", "tabs": ["d2"]},
                   "items": {"d2": {"kind": "pr", "title": "x", "props": {"n": 1}}}});
    let l: SpaceLayout = serde_json::from_value(v).unwrap();
    assert_eq!(l.items["d2"].kind, "pr");
    assert_eq!(serde_json::from_value::<SpaceLayout>(serde_json::to_value(&l).unwrap()).unwrap(), l);
}

#[test]
fn bad_node_is_rejected() {
    assert!(serde_json::from_value::<GNode>(json!({"pane": "%1"})).is_err());
    assert!(serde_json::from_value::<GNode>(json!({"split": "row"})).is_err());
}

#[test]
fn migration_puts_all_tabs_in_one_group() {
    let l = reconcile(None, &ids(&["t1", "t2"]));
    assert_eq!(l.all_items_in_order(), ids(&["t1", "t2"]));
    assert_eq!(l.group_ids(), vec![l.focused.clone()]);
}

#[test]
fn gone_tab_is_dropped_and_emptied_group_collapses() {
    let l = layout(split(Dir::Row, group("g_1", &["t1"]), group("g_2", &["t2"])), "g_2");
    let r = reconcile(Some(l), &ids(&["t1"]));
    assert_eq!(r.group_ids(), ids(&["g_1"]));
    assert_eq!(r.focused, "g_1");
}

#[test]
fn new_tab_goes_to_focused_group() {
    let l = layout(split(Dir::Row, group("g_1", &["t1"]), group("g_2", &["t2"])), "g_2");
    let r = reconcile(Some(l), &ids(&["t1", "t2", "t3"]));
    assert_eq!(r.group_of("t3").as_deref(), Some("g_2"));
}

#[test]
fn explicit_empty_group_survives() {
    let l = layout(split(Dir::Row, group("g_1", &["t1"]), group("g_2", &[])), "g_2");
    assert_eq!(reconcile(Some(l), &ids(&["t1"])).group_ids(), ids(&["g_1", "g_2"]));
}

#[test]
fn items_without_a_group_are_dropped_and_dupes_kept_once() {
    let mut l = layout(split(Dir::Row, group("g_1", &["t1", "d9"]), group("g_2", &["t1"])), "g_1");
    l.items.insert("d9".into(), doc("diff"));
    l.items.insert("d8".into(), doc("file"));
    let r = reconcile(Some(l), &ids(&["t1"]));
    assert!(r.items.contains_key("d9") && !r.items.contains_key("d8"));
    assert_eq!(r.all_items_in_order(), ids(&["t1", "d9"]));
}

#[test]
fn bad_active_and_focused_are_fixed() {
    let mut l = layout(group("g_1", &["t1", "t2"]), "gone");
    if let GNode::Group { active, .. } = &mut l.root {
        *active = Some("zzz".into());
    }
    let r = reconcile(Some(l), &ids(&["t1", "t2"]));
    assert_eq!(r.focused, "g_1");
    assert!(matches!(r.root, GNode::Group { active: Some(ref a), .. } if a == "t1"));
}

#[test]
fn reconcile_is_idempotent() {
    let l = layout(split(Dir::Col, group("g_1", &["t1", "t5"]), group("g_2", &["t2"])), "g_2");
    let once = reconcile(Some(l), &ids(&["t1", "t2", "t3"]));
    assert_eq!(reconcile(Some(once.clone()), &ids(&["t1", "t2", "t3"])), once);
}

#[test]
fn only_group_empties_but_stays() {
    let r = reconcile(Some(layout(group("g_1", &["t1"]), "g_1")), &[]);
    assert_eq!(r.group_ids(), ids(&["g_1"]));
}
