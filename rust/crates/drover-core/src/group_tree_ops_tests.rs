use std::collections::BTreeMap;

use serde_json::Map;

use super::*;
use crate::group_tree::{group_leaf, GNode};

fn two_groups() -> SpaceLayout {
    let root = GNode::Split {
        split: Dir::Row,
        ratio: 0.5,
        a: Box::new(group_leaf("ga", vec!["t1".into(), "t2".into()])),
        b: Box::new(group_leaf("gb", vec!["t3".into()])),
    };
    SpaceLayout { v: 1, root, focused: "ga".into(), items: BTreeMap::new() }
}

fn item(kind: &str) -> Item {
    Item { kind: kind.into(), title: String::new(), props: Map::new() }
}

fn tabs(l: &SpaceLayout, g: &str) -> Vec<String> {
    crate::group_tree::groups(&l.root).into_iter().find(|(id, _)| *id == g).map(|(_, t)| t.to_vec()).unwrap_or_default()
}

#[test]
fn open_doc_adds_item_and_focuses() {
    let mut l = two_groups();
    l.open("d9", Some(item("diff")), "gb").unwrap();
    assert_eq!(tabs(&l, "gb"), ["t3", "d9"]);
    assert_eq!(l.focused, "gb");
    assert_eq!(l.kind_of("d9"), "diff");
    assert_eq!(l.kind_of("t1"), "terminal");
}

#[test]
fn open_rejects_duplicates_empty_kind_unknown_group_and_big_props() {
    let mut l = two_groups();
    assert!(l.open("t1", None, "ga").is_err());
    assert!(l.open("d1", Some(item("")), "ga").is_err());
    assert!(l.open("d1", Some(item("file")), "nope").is_err());
    let mut big = item("file");
    big.props.insert("x".into(), "a".repeat(5000).into());
    assert!(l.open("d1", Some(big), "ga").is_err());
    assert!(!l.items.contains_key("d1"));
}

#[test]
fn reorder_inside_group() {
    let mut l = two_groups();
    l.move_item("t2", "ga", 0).unwrap();
    assert_eq!(tabs(&l, "ga"), ["t2", "t1"]);
}

#[test]
fn move_to_other_group_collapses_emptied_source() {
    let mut l = two_groups();
    l.move_item("t3", "ga", 99).unwrap();
    assert_eq!(tabs(&l, "ga"), ["t1", "t2", "t3"]);
    assert_eq!(l.group_ids(), ["ga"]);
}

#[test]
fn split_right_makes_new_group_after_target() {
    let mut l = two_groups();
    let g = l.split_to("t2", "ga", Dir::Row).unwrap();
    assert_eq!(l.group_ids(), ["ga".to_string(), g.clone(), "gb".to_string()]);
    assert_eq!(tabs(&l, &g), ["t2"]);
    assert_eq!(l.focused, g);
}

#[test]
fn split_nests_and_alone_in_own_group_is_error() {
    let mut l = two_groups();
    assert!(l.split_to("t3", "gb", Dir::Col).is_err());
    let g = l.split_to("t2", "gb", Dir::Col).unwrap();
    assert_eq!(l.group_ids(), ["ga".to_string(), "gb".to_string(), g]);
}

#[test]
fn split_empty_then_close_last_keeps_nothing_dangling() {
    let mut l = two_groups();
    let g = l.split_empty("gb", Dir::Row).unwrap();
    assert!(tabs(&l, &g).is_empty());
    l.close("t3").unwrap();
    assert_eq!(l.group_ids(), ["ga".to_string(), g]);
}

#[test]
fn close_removes_doc_and_keeps_last_group() {
    let mut l = two_groups();
    l.open("d9", Some(item("file")), "gb").unwrap();
    l.close("d9").unwrap();
    assert!(l.items.is_empty() && l.close("d9").is_err());
    l.close("t3").unwrap();
    l.close("t1").unwrap();
    l.close("t2").unwrap();
    assert_eq!(l.group_ids(), ["ga"]);
}

#[test]
fn ratio_is_clamped_and_path_checked() {
    let mut l = two_groups();
    l.set_ratio("", 0.99).unwrap();
    assert!(matches!(l.root, GNode::Split { ratio, .. } if ratio == 0.9));
    l.set_ratio("", 0.0).unwrap();
    assert!(matches!(l.root, GNode::Split { ratio, .. } if ratio == 0.1));
    assert!(l.set_ratio("a", 0.5).is_err() && l.set_ratio("", f64::NAN).is_err());
}

#[test]
fn focus_checks_group_and_item() {
    let mut l = two_groups();
    l.focus("ga", Some("t2")).unwrap();
    assert!(l.focus("ga", Some("t3")).is_err() && l.focus("zz", None).is_err());
}

#[test]
fn step_wraps_all_kinds_and_same_kind() {
    let mut l = two_groups();
    l.open("d9", Some(item("diff")), "ga").unwrap();
    assert_eq!(l.step("d9", 1, false).as_deref(), Some("t3"));
    assert_eq!(l.step("t1", -1, false).as_deref(), Some("t3"));
    assert_eq!(l.step("t1", 1, true).as_deref(), Some("t2"));
    assert_eq!(l.step("d9", 1, true), None);
}

#[test]
fn close_group_removes_only_an_empty_group_that_is_not_the_last() {
    let mut l = two_groups();
    let g = l.split_empty("gb", Dir::Row).unwrap();
    assert!(l.close_group("gb").is_err(), "has tabs");
    assert!(l.close_group("g_none").is_err());
    l.close_group(&g).unwrap();
    assert_eq!(l.group_ids(), ["ga".to_string(), "gb".to_string()]);
    assert_ne!(l.focused, g, "focus leaves the closed group");
    let mut one = SpaceLayout { v: 1, root: group_leaf("ga", vec![]), focused: "ga".into(), items: BTreeMap::new() };
    assert!(one.close_group("ga").is_err(), "the only group stays");
}
