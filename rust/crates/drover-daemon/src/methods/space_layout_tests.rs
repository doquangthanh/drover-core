use serde_json::{Value, json};

use super::*;
use crate::rpc::{E_BAD_PARAMS, E_NOT_FOUND};
use crate::space_layouts::tests::with_tabs;

fn layout_of(out: &Value) -> SpaceLayout {
    serde_json::from_value(out["space_layout"].clone()).unwrap()
}

fn code(r: RpcResult) -> i64 {
    r.expect_err("expected an error").code
}

#[test]
fn open_adds_a_doc_to_the_focused_group_and_returns_ids() {
    let (mut m, sid, tabs) = with_tabs();
    let out = open(&mut m, &json!({"space": sid, "kind": "diff", "props": {"path": "src/a.rs", "base": "main"}, "title": "a.rs"})).unwrap();
    let l = layout_of(&out);
    let id = out["item"].as_str().unwrap();
    assert_eq!(l.group_of(id).as_deref(), out["group"].as_str());
    assert_eq!(l.items[id].kind, "diff");
    assert_eq!(l.all_items_in_order(), [tabs[0].as_str(), tabs[1].as_str(), id]);
    assert_eq!(l.focused, out["group"].as_str().unwrap());
}

#[test]
fn open_with_split_makes_a_new_group() {
    let (mut m, sid, _) = with_tabs();
    let out = open(&mut m, &json!({"space": sid, "kind": "browser", "props": {"url": "http://localhost:3000"}, "split": "down"})).unwrap();
    let l = layout_of(&out);
    assert_eq!(l.group_ids().len(), 2);
    assert_eq!(l.group_ids()[1], out["group"].as_str().unwrap());
}

#[test]
fn open_rejects_bad_kind_url_paths_and_missing_props() {
    let (mut m, sid, _) = with_tabs();
    let attempts = [
        json!({"space": sid, "kind": "pr", "props": {}}),
        json!({"space": sid, "kind": "browser", "props": {"url": "javascript:alert(1)"}}),
        json!({"space": sid, "kind": "browser", "props": {"url": "file:///etc/passwd"}}),
        json!({"space": sid, "kind": "file", "props": {"path": "../secret"}}),
        json!({"space": sid, "kind": "file", "props": {"path": "/etc/passwd"}}),
        json!({"space": sid, "kind": "diff", "props": {"path": "C:\\x"}}),
        json!({"space": sid, "kind": "diff", "props": {}}),
        json!({"space": sid, "kind": "file"}),
        json!({"space": sid, "kind": "file", "props": {"path": "a"}, "split": "left"}),
    ];
    for p in attempts {
        assert_eq!(code(open(&mut m, &p)), E_BAD_PARAMS, "{p}");
    }
}

#[test]
fn unknown_space_is_not_found_and_missing_space_is_bad_params() {
    let (mut m, _, _) = with_tabs();
    assert_eq!(code(focus(&mut m, &json!({"space": "s_none", "group": "g1"}))), E_NOT_FOUND);
    assert_eq!(code(focus(&mut m, &json!({"group": "g1"}))), E_BAD_PARAMS);
}

#[test]
fn split_move_focus_and_ratio_edit_the_tree() {
    let (mut m, sid, tabs) = with_tabs();
    let g = layout_of(&open(&mut m, &json!({"space": sid, "kind": "file", "props": {"path": "a.md"}})).unwrap()).focused;
    let out = split(&mut m, &json!({"space": sid, "item": tabs[1], "group": g, "direction": "right"})).unwrap();
    let g2 = out["group"].as_str().unwrap().to_string();
    assert_eq!(layout_of(&out).group_ids(), [g.clone(), g2.clone()]);
    let out = move_item(&mut m, &json!({"space": sid, "item": tabs[1], "group": g, "index": 0})).unwrap();
    assert_eq!(layout_of(&out).group_ids(), [g.clone()], "emptied group collapses");
    let out = split_empty(&mut m, &json!({"space": sid, "group": g, "direction": "down"})).unwrap();
    let empty = out["group"].as_str().unwrap().to_string();
    assert_eq!(code(close_group(&mut m, &json!({"space": sid, "group": g}))), E_BAD_PARAMS, "has tabs");
    let out = close_group(&mut m, &json!({"space": sid, "group": empty})).unwrap();
    assert_eq!(layout_of(&out).group_ids(), [g.clone()]);
    let empty = split_empty(&mut m, &json!({"space": sid, "group": g, "direction": "down"})).unwrap()["group"].as_str().unwrap().to_string();
    assert_eq!(layout_of(&focus(&mut m, &json!({"space": sid, "group": g, "item": tabs[1]})).unwrap()).focused, g);
    assert_eq!(code(focus(&mut m, &json!({"space": sid, "group": empty, "item": tabs[1]}))), E_BAD_PARAMS);
    let out = set_ratio(&mut m, &json!({"space": sid, "path": "", "ratio": 0.99})).unwrap();
    assert!(matches!(layout_of(&out).root, drover_core::group_tree::GNode::Split { ratio, .. } if ratio == 0.9));
    assert_eq!(code(set_ratio(&mut m, &json!({"space": sid, "path": "a", "ratio": 0.5}))), E_BAD_PARAMS);
    assert_eq!(code(set_ratio(&mut m, &json!({"space": sid, "path": ""}))), E_BAD_PARAMS);
}

#[test]
fn a_failed_edit_changes_nothing() {
    let (mut m, sid, tabs) = with_tabs();
    let before = open(&mut m, &json!({"space": sid, "kind": "file", "props": {"path": "a.md"}})).unwrap()["space_layout"].clone();
    assert!(split(&mut m, &json!({"space": sid, "item": tabs[0], "group": "g_none"})).is_err());
    assert_eq!(crate::space_layouts::reconciled(&m)[&sid], before);
}

#[test]
fn close_drops_a_doc_and_closes_a_terminal_tab() {
    let (mut m, sid, tabs) = with_tabs();
    let id = open(&mut m, &json!({"space": sid, "kind": "file", "props": {"path": "a.md"}})).unwrap()["item"].as_str().unwrap().to_string();
    let l = layout_of(&close(&mut m, &json!({"space": sid, "item": id})).unwrap());
    assert!(l.items.is_empty());
    let l = layout_of(&close(&mut m, &json!({"space": sid, "item": tabs[0]})).unwrap());
    assert!(!m.tabs.contains_key(&tabs[0]));
    assert_eq!(l.all_items_in_order(), [tabs[1].as_str()]);
    assert_eq!(code(close(&mut m, &json!({"space": sid, "item": "t_none"}))), E_BAD_PARAMS);
}
