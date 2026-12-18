//! RPC methods that edit a space's outer pane tree (tab groups): `layout.*`. See `drover_core::group_tree`.
//! Every method returns `{"space_layout": <the new layout>, ...ids it made}` so callers never guess ids.
//! Terminal tabs are Drover tabs (`tab.create`, `tab.close`); `layout.open` is for diff / file / browser tabs.

use std::sync::Arc;

use serde_json::{Value, json};

use drover_core::group_tree::{Item, SpaceLayout};
use drover_core::workspace_models::new_id;

use super::layout::direction;
use super::workspace::close_tab;
use crate::ctx::Ctx;
use crate::manager::Manager;
use crate::method;
use crate::rpc::{MethodSpec, RpcResult, bad, need_str, not_found, opt_f64, opt_i64, opt_str};
use crate::space_layouts::{EditError, edit};

const KINDS: [&str; 3] = ["diff", "file", "browser"];

pub fn methods() -> Vec<MethodSpec> {
    vec![
        method!("layout.open", "Open a diff, file or browser tab in a group (or in a new split)", "space, kind: diff|file|browser, props, title?, group?, split?: right|down", open_rpc),
        method!("layout.move", "Reorder a tab or move it to another group", "space, item, group, index?", move_rpc),
        method!("layout.split", "Move a tab into a new group after a group (right or down)", "space, item, group, direction?: right|down", split_rpc),
        method!("layout.split_empty", "New empty group after a group (right or down)", "space, group, direction?: right|down", split_empty_rpc),
        method!("layout.close_group", "Close an empty group (not the only one)", "space, group", close_group_rpc),
        method!("layout.close", "Close a doc tab, or a terminal tab with all its panes", "space, item", close_rpc),
        method!("layout.focus", "Focus a group and optionally make one of its tabs active", "space, group, item?", focus_rpc),
        method!("layout.set_ratio", "Move a divider of the outer tree (0.1-0.9); path is a/b steps, empty = root", "space, path?, ratio", set_ratio_rpc),
    ]
}

/// Run `f` on the space's layout; the reply carries the new layout plus whatever `f` returned.
fn run(m: &Manager, p: &Value, f: impl FnOnce(&mut SpaceLayout) -> Result<Value, String>) -> RpcResult {
    let space = need_str(p, "space")?;
    let mut extra = Value::Null;
    let layout = edit(m, &space, |l| f(l).map(|v| extra = v)).map_err(|e| match e {
        EditError::NoSpace => not_found(&space),
        EditError::Bad(why) => bad(why),
    })?;
    m.changed();
    let mut out = json!({"space_layout": layout});
    if let (Some(o), Some(e)) = (out.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    Ok(out)
}

/// Props rules: browser needs an http(s) url; file and diff paths stay relative to the space (no `..`, no drive).
fn check_props(kind: &str, props: &serde_json::Map<String, Value>) -> Result<(), String> {
    let text = |k: &str| props.get(k).and_then(Value::as_str).unwrap_or("");
    match kind {
        "browser" if !(text("url").starts_with("http://") || text("url").starts_with("https://")) => {
            Err("browser props.url must start with http:// or https://".into())
        }
        "file" | "diff" => {
            let path = text("path");
            let bad_path = path.is_empty() || path.starts_with(['/', '\\']) || path.contains(':') || path.split(['/', '\\']).any(|c| c == "..");
            if bad_path { Err(format!("{kind} props.path must be a relative path inside the space")) } else { Ok(()) }
        }
        _ => Ok(()),
    }
}

pub fn open(m: &mut Manager, p: &Value) -> RpcResult {
    let kind = need_str(p, "kind")?;
    if !KINDS.contains(&kind.as_str()) {
        return Err(bad(format!("kind must be one of {}", KINDS.join(", "))));
    }
    let props = p.get("props").and_then(Value::as_object).cloned().ok_or_else(|| bad("props must be an object"))?;
    check_props(&kind, &props).map_err(bad)?;
    let (title, group, split) = (opt_str(p, "title"), opt_str(p, "group"), opt_str(p, "split"));
    let dir = if split.is_empty() { None } else { Some(direction(&json!({"direction": split}))?) };
    let item = Item { kind, title: title.chars().take(120).collect(), props };
    run(m, p, |l| {
        let id = new_id("d");
        let mut target = if group.is_empty() { l.focused.clone() } else { group };
        if let Some(dir) = dir {
            target = l.split_empty(&target, dir)?;
        }
        l.open(&id, Some(item), &target)?;
        Ok(json!({"item": id, "group": target}))
    })
}

pub fn move_item(m: &mut Manager, p: &Value) -> RpcResult {
    let (item, group) = (need_str(p, "item")?, need_str(p, "group")?);
    let index = usize::try_from(opt_i64(p, "index", i64::MAX)?.max(0)).unwrap_or(usize::MAX);
    run(m, p, |l| l.move_item(&item, &group, index).map(|_| Value::Null))
}

pub fn split(m: &mut Manager, p: &Value) -> RpcResult {
    let (item, group, dir) = (need_str(p, "item")?, need_str(p, "group")?, direction(p)?);
    run(m, p, |l| l.split_to(&item, &group, dir).map(|g| json!({"group": g})))
}

pub fn split_empty(m: &mut Manager, p: &Value) -> RpcResult {
    let (group, dir) = (need_str(p, "group")?, direction(p)?);
    run(m, p, |l| l.split_empty(&group, dir).map(|g| json!({"group": g})))
}

pub fn close(m: &mut Manager, p: &Value) -> RpcResult {
    let (space, item) = (need_str(p, "space")?, need_str(p, "item")?);
    // A terminal tab is a Drover tab: closing it kills its panes. The layout drops the reference on its own.
    if m.tabs.get(&item).is_some_and(|t| t.space_id == space) {
        close_tab(m, &item)?;
        return run(m, p, |_| Ok(Value::Null));
    }
    run(m, p, |l| l.close(&item).map(|_| Value::Null))
}

pub fn close_group(m: &mut Manager, p: &Value) -> RpcResult {
    let group = need_str(p, "group")?;
    run(m, p, |l| l.close_group(&group).map(|_| Value::Null))
}

pub fn focus(m: &mut Manager, p: &Value) -> RpcResult {
    let (group, item) = (need_str(p, "group")?, opt_str(p, "item"));
    run(m, p, |l| l.focus(&group, Some(item.as_str()).filter(|i| !i.is_empty())).map(|_| Value::Null))
}

pub fn set_ratio(m: &mut Manager, p: &Value) -> RpcResult {
    let path = opt_str(p, "path");
    if p.get("ratio").is_none_or(Value::is_null) {
        return Err(bad("missing parameter: ratio"));
    }
    let ratio = opt_f64(p, "ratio", 0.5)?;
    run(m, p, |l| l.set_ratio(&path, ratio).map(|_| Value::Null))
}

macro_rules! rpc {
    ($name:ident, $f:ident) => {
        async fn $name(ctx: Arc<Ctx>, p: Value) -> RpcResult {
            $f(&mut ctx.manager.lock().unwrap(), &p)
        }
    };
}
rpc!(open_rpc, open);
rpc!(move_rpc, move_item);
rpc!(split_rpc, split);
rpc!(split_empty_rpc, split_empty);
rpc!(close_rpc, close);
rpc!(close_group_rpc, close_group);
rpc!(focus_rpc, focus);
rpc!(set_ratio_rpc, set_ratio);

#[cfg(test)]
#[path = "space_layout_tests.rs"]
mod tests;
