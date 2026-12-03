//! Outer pane tree of a space (Orca-style tab groups). Pure data, no I/O.
//!
//! One entry per space, stored beside (never inside) the inner terminal layout:
//!   `{"v":1, "focused":"g7", "root": <gnode>, "items": {"d9": {"kind":"diff","title":"..","props":{..}}}}`
//! `<gnode>` is a group leaf `{"group":"g7","tabs":["t3","d9"],"active":"t3"}` or
//! `{"split":"row"|"col","ratio":0.6,"a":<gnode>,"b":<gnode>}` ("row" = side by side, "col" = stacked).
//! A `tabs` entry is either a Drover tab id (a terminal tab, owned by the daemon) or a key of `items`
//! (a diff / file / browser doc). Unknown `kind`s are kept as they are, so newer kinds round-trip.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use crate::layout_tree::Dir;
use crate::workspace_models::new_id;

pub const MAX_ITEMS: usize = 256;
pub const MAX_PROPS_BYTES: usize = 4096;

fn half() -> f64 {
    0.5
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GNode {
    Group {
        group: String,
        tabs: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active: Option<String>,
    },
    Split {
        split: Dir,
        #[serde(default = "half")]
        ratio: f64,
        a: Box<GNode>,
        b: Box<GNode>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub props: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpaceLayout {
    #[serde(default = "one")]
    pub v: u32,
    pub root: GNode,
    pub focused: String,
    #[serde(default)]
    pub items: BTreeMap<String, Item>,
}

pub fn group_leaf(id: &str, tabs: Vec<String>) -> GNode {
    let active = tabs.first().cloned();
    GNode::Group { group: id.to_string(), tabs, active }
}

/// Group leaves in tree order (left/top first).
pub fn groups(node: &GNode) -> Vec<(&str, &[String])> {
    match node {
        GNode::Group { group, tabs, .. } => vec![(group.as_str(), tabs.as_slice())],
        GNode::Split { a, b, .. } => groups(a).into_iter().chain(groups(b)).collect(),
    }
}

/// Mutable view of one group's tab list and active tab.
pub fn group_mut<'a>(node: &'a mut GNode, id: &str) -> Option<(&'a mut Vec<String>, &'a mut Option<String>)> {
    match node {
        GNode::Group { group, tabs, active } => (group == id).then_some((tabs, active)),
        GNode::Split { a, b, .. } => group_mut(a, id).or_else(|| group_mut(b, id)),
    }
}

impl SpaceLayout {
    pub fn group_ids(&self) -> Vec<String> {
        groups(&self.root).iter().map(|(g, _)| g.to_string()).collect()
    }

    pub fn group_of(&self, item: &str) -> Option<String> {
        groups(&self.root).into_iter().find(|(_, t)| t.iter().any(|i| i == item)).map(|(g, _)| g.to_string())
    }

    /// Every tab/doc id in tree order (used by next/previous chords).
    pub fn all_items_in_order(&self) -> Vec<String> {
        groups(&self.root).into_iter().flat_map(|(_, t)| t.iter().cloned()).collect()
    }
}

/// Repair `layout` against the space's current tab ids (creation order). `None` migrates a space that has
/// no outer tree yet: one group holding all its tabs. Idempotent: reconciling the result changes nothing.
pub fn reconcile(layout: Option<SpaceLayout>, tab_ids: &[String]) -> SpaceLayout {
    let Some(mut l) = layout else {
        let g = new_id("g");
        return SpaceLayout { v: 1, root: group_leaf(&g, tab_ids.to_vec()), focused: g, items: BTreeMap::new() };
    };
    let first_group = l.group_ids().remove(0);
    let valid: HashSet<&str> = tab_ids.iter().map(String::as_str).chain(l.items.keys().map(String::as_str)).collect();
    let mut seen = HashSet::new();
    l.root = prune(&l.root, &valid, &mut seen).unwrap_or_else(|| group_leaf(&first_group, Vec::new()));
    l.items.retain(|id, _| seen.contains(id.as_str()));
    let ids = l.group_ids();
    if !ids.contains(&l.focused) {
        l.focused = ids[0].clone();
    }
    let missing: Vec<String> = tab_ids.iter().filter(|t| !seen.contains(t.as_str())).cloned().collect();
    let focused = l.focused.clone();
    if let Some((tabs, _)) = group_mut(&mut l.root, &focused) {
        tabs.extend(missing);
    }
    fix_active(&mut l.root);
    l
}

/// Drop gone / duplicate refs. A group that LOST refs and is now empty collapses (never the root:
/// an explicit empty group made by "split empty" is kept).
fn prune(node: &GNode, valid: &HashSet<&str>, seen: &mut HashSet<String>) -> Option<GNode> {
    match node {
        GNode::Group { group, tabs, active } => {
            let kept: Vec<String> =
                tabs.iter().filter(|t| valid.contains(t.as_str()) && seen.insert((*t).clone())).cloned().collect();
            if kept.is_empty() && !tabs.is_empty() {
                return None;
            }
            Some(GNode::Group { group: group.clone(), tabs: kept, active: active.clone() })
        }
        GNode::Split { split, ratio, a, b } => match (prune(a, valid, seen), prune(b, valid, seen)) {
            (Some(a), Some(b)) => Some(GNode::Split { split: *split, ratio: *ratio, a: Box::new(a), b: Box::new(b) }),
            (a, b) => a.or(b),
        },
    }
}

fn fix_active(node: &mut GNode) {
    match node {
        GNode::Group { tabs, active, .. } => {
            if !active.as_ref().is_some_and(|a| tabs.contains(a)) {
                *active = tabs.first().cloned();
            }
        }
        GNode::Split { a, b, .. } => {
            fix_active(a);
            fix_active(b);
        }
    }
}

#[cfg(test)]
#[path = "group_tree_tests.rs"]
mod tests;
