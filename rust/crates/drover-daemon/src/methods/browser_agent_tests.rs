use serde_json::json;

use super::*;
use crate::space_layouts::tests::with_tabs;

#[test]
fn only_known_actions_with_object_args_pass() {
    let (a, args) = check_request(&json!({"action": "click", "args": {"selector": "#pay"}})).unwrap();
    assert_eq!((a.as_str(), args["selector"].as_str()), ("click", Some("#pay")));
    assert_eq!(check_request(&json!({"action": "url"})).unwrap().1, json!({}));
    assert!(check_request(&json!({"action": "eval", "args": {}})).is_err());
    assert!(check_request(&json!({"action": "click", "args": "x"})).is_err());
    assert!(check_request(&json!({})).is_err());
}

#[test]
fn the_space_is_given_or_comes_from_the_calling_pane() {
    let (m, sid, _) = with_tabs();
    assert_eq!(space_for(&m, &json!({"space": sid})).unwrap(), sid);
    assert!(space_for(&m, &json!({"space": "nope"})).is_err());
    assert!(space_for(&m, &json!({"caller": "%999"})).is_err()); // not a pane here
    assert!(space_for(&m, &json!({})).is_err());
}

#[test]
fn an_answer_reaches_its_request_once() {
    let (tx, mut rx) = oneshot::channel();
    PENDING.lock().unwrap().insert("t1".into(), tx);
    assert!(deliver("t1", json!({"result": {"text": "ok"}, "error": null})));
    assert!(!deliver("t1", json!({}))); // already answered
    assert_eq!(outcome(rx.try_recv().unwrap()).unwrap(), json!({"text": "ok"}));
    assert_eq!(outcome(json!({"error": "No page"})).unwrap_err().message, "No page");
}
