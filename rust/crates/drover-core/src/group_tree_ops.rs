//! Edits on a `SpaceLayout` (see `group_tree`). Each op mutates in place and returns `Err(reason)` without
//! changing anything when the request is invalid.

use crate::group_tree::{group_leaf, group_mut, Dir, GNode, Item, SpaceLayout, MAX_ITEMS, MAX_PROPS_BYTES};
use crate::workspace_models::new_id;

impl SpaceLayout {
    /// Kind of a tab: a doc's own kind, or "terminal" for a Drover tab id.
    pub fn kind_of(&self, id: &str) -> String {
        self.items.get(id).map_or_else(|| "terminal".to_string(), |i| i.kind.clone())
    }

    /// Add a tab (`item` = None) or a doc (`item` = Some) to `group` and focus it.
    pub fn open(&mut self, id: &str, item: Option<Item>, group: &str) -> Result<(), String> {
        if self.group_of(id).is_some() {
            return Err(format!("{id} is already open"));
        }
        if let Some(it) = &item {
            if it.kind.is_empty() {
                return Err("item kind is empty".into());
            }
            if self.items.len() >= MAX_ITEMS {
                return Err(format!("too many items (max {MAX_ITEMS})"));
            }
            if serde_json::to_vec(&it.props).map_or(true, |b| b.len() > MAX_PROPS_BYTES) {
                return Err(format!("item props larger than {MAX_PROPS_BYTES} bytes"));
            }
        }
        let (tabs, _) = group_mut(&mut self.root, group).ok_or_else(|| format!("no group {group}"))?;
        tabs.push(id.to_string());
        if let Some(it) = item {
            self.items.insert(id.to_string(), it);
        }
        self.activate(id);
        Ok(())
    }

    /// Reorder inside a group or move to another group at `index` (clamped). An emptied source group collapses.
    pub fn move_item(&mut self, id: &str, to_group: &str, index: usize) -> Result<(), String> {
        let from = self.group_of(id).ok_or_else(|| format!("{id} is not open"))?;
        if !self.group_ids().iter().any(|g| g == to_group) {
            return Err(format!("no group {to_group}"));
        }
        detach(&mut self.root, &from, id);
        let (tabs, _) = group_mut(&mut self.root, to_group).ok_or("target group vanished")?;
        tabs.insert(index.min(tabs.len()), id.to_string());
        self.drop_if_empty(&from);
        self.activate(id);
        Ok(())
    }

    /// Move `id` into a NEW group placed after `target` (right for Row, below for Col).
    pub fn split_to(&mut self, id: &str, target: &str, dir: Dir) -> Result<String, String> {
        let from = self.group_of(id).ok_or_else(|| format!("{id} is not open"))?;
        let alone = groups_len(&self.root, &from) == 1;
        if from == target && alone {
            return Err("it is alone in its group; nothing to split".into());
        }
        if !self.group_ids().iter().any(|g| g == target) {
            return Err(format!("no group {target}"));
        }
        detach(&mut self.root, &from, id);
        let new = new_id("g");
        self.root = split_group(&self.root, target, dir, group_leaf(&new, vec![id.to_string()]));
        self.drop_if_empty(&from);
        self.activate(id);
        Ok(new)
    }

    /// New empty group after `target` (the "/" quick-open pane).
    pub fn split_empty(&mut self, target: &str, dir: Dir) -> Result<String, String> {
        if !self.group_ids().iter().any(|g| g == target) {
            return Err(format!("no group {target}"));
        }
        let new = new_id("g");
        self.root = split_group(&self.root, target, dir, group_leaf(&new, Vec::new()));
        self.focused = new.clone();
        Ok(new)
    }

    /// Remove the reference (and the doc). A group left empty collapses unless it is the only one.
    pub fn close(&mut self, id: &str) -> Result<(), String> {
        let from = self.group_of(id).ok_or_else(|| format!("{id} is not open"))?;
        detach(&mut self.root, &from, id);
        self.items.remove(id);
        self.drop_if_empty(&from);
        Ok(())
    }

    /// Remove an empty group (made by "split empty"); a group with tabs, or the only group, stays.
    pub fn close_group(&mut self, group: &str) -> Result<(), String> {
        let (tabs, _) = group_mut(&mut self.root, group).ok_or_else(|| format!("no group {group}"))?;
        if !tabs.is_empty() {
            return Err(format!("group {group} still has tabs"));
        }
        if self.group_ids().len() < 2 {
            return Err("the only group cannot be closed".into());
        }
        self.drop_if_empty(group);
        Ok(())
    }

    /// Ratio of the split at `path` ("" = root, then "a"/"b"), clamped to 0.1..=0.9.
    pub fn set_ratio(&mut self, path: &str, ratio: f64) -> Result<(), String> {
        if !ratio.is_finite() {
            return Err("ratio is not a number".into());
        }
        set_ratio_at(&mut self.root, path, ratio.clamp(0.1, 0.9)).then_some(()).ok_or_else(|| format!("no split at '{path}'"))
    }

    pub fn focus(&mut self, group: &str, item: Option<&str>) -> Result<(), String> {
        if !self.group_ids().iter().any(|g| g == group) {
            return Err(format!("no group {group}"));
        }
        self.focused = group.to_string();
        match item {
            Some(id) => {
                let (tabs, active) = group_mut(&mut self.root, group).ok_or("group vanished")?;
                tabs.iter().any(|t| t == id).then(|| *active = Some(id.to_string())).ok_or_else(|| format!("{id} is not in {group}"))
            }
            None => Ok(()),
        }
    }

    /// Next (`delta` > 0) or previous item in tree order, wrapping. `same_kind` skips other kinds.
    /// Activates and returns it; None when there is nothing to step to.
    pub fn step(&mut self, from: &str, delta: i32, same_kind: bool) -> Option<String> {
        let kind = self.kind_of(from);
        let order: Vec<String> =
            self.all_items_in_order().into_iter().filter(|i| !same_kind || self.kind_of(i) == kind).collect();
        let pos = order.iter().position(|i| i == from)? as i64;
        let to = order.get((pos + i64::from(delta)).rem_euclid(order.len() as i64) as usize)?.clone();
        (to != from).then(|| {
            self.activate(&to);
            to
        })
    }

    fn activate(&mut self, id: &str) {
        if let Some(g) = self.group_of(id) {
            if let Some((_, active)) = group_mut(&mut self.root, &g) {
                *active = Some(id.to_string());
            }
            self.focused = g;
        }
    }

    fn drop_if_empty(&mut self, group: &str) {
        let empty = group_mut(&mut self.root, group).is_some_and(|(t, _)| t.is_empty());
        if empty && self.group_ids().len() > 1 {
            if let Some(root) = remove_group(&self.root, group) {
                self.root = root;
            }
            if self.focused == group {
                self.focused = self.group_ids()[0].clone();
            }
        }
    }
}

fn groups_len(root: &GNode, group: &str) -> usize {
    crate::group_tree::groups(root).into_iter().find(|(g, _)| *g == group).map_or(0, |(_, t)| t.len())
}

/// Take `id` out of `group`; the group's active tab moves to a neighbour when it was the active one.
fn detach(root: &mut GNode, group: &str, id: &str) {
    if let Some((tabs, active)) = group_mut(root, group) {
        let at = tabs.iter().position(|t| t == id).unwrap_or(0);
        tabs.retain(|t| t != id);
        if active.as_deref() == Some(id) {
            *active = tabs.get(at.min(tabs.len().saturating_sub(1))).cloned();
        }
    }
}

fn split_group(node: &GNode, target: &str, dir: Dir, new: GNode) -> GNode {
    match node {
        GNode::Group { group, .. } if group == target => {
            GNode::Split { split: dir, ratio: 0.5, a: Box::new(node.clone()), b: Box::new(new) }
        }
        GNode::Group { .. } => node.clone(),
        GNode::Split { split, ratio, a, b } => GNode::Split {
            split: *split,
            ratio: *ratio,
            a: Box::new(split_group(a, target, dir, new.clone())),
            b: Box::new(split_group(b, target, dir, new)),
        },
    }
}

/// Remove a group leaf; its sibling takes the parent's place.
fn remove_group(node: &GNode, id: &str) -> Option<GNode> {
    match node {
        GNode::Group { group, .. } => (group != id).then(|| node.clone()),
        GNode::Split { split, ratio, a, b } => match (remove_group(a, id), remove_group(b, id)) {
            (Some(a), Some(b)) => Some(GNode::Split { split: *split, ratio: *ratio, a: Box::new(a), b: Box::new(b) }),
            (a, b) => a.or(b),
        },
    }
}

fn set_ratio_at(node: &mut GNode, path: &str, new: f64) -> bool {
    let GNode::Split { ratio, a, b, .. } = node else { return false };
    match path.chars().next() {
        None => {
            *ratio = new;
            true
        }
        Some('a') => set_ratio_at(a, &path[1..], new),
        Some('b') => set_ratio_at(b, &path[1..], new),
        Some(_) => false,
    }
}

#[cfg(test)]
#[path = "group_tree_ops_tests.rs"]
mod tests;
