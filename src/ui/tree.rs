//! Profile layout tree, addressed by paths of child indexes: `{ row | column: [...], align? }` containers
//! and `{ widget, ...options }` leaves.

use serde_json::{Value, json};

fn key(node: &Value) -> Option<&'static str> {
    ["row", "column"].into_iter().find(|k| node[*k].is_array())
}

pub fn children(node: &Value) -> Option<&Vec<Value>> {
    node[key(node)?].as_array()
}

pub fn children_mut(node: &mut Value) -> Option<&mut Vec<Value>> {
    node.get_mut(key(node)?)?.as_array_mut()
}

pub fn get<'a>(root: &'a Value, path: &[usize]) -> Option<&'a Value> {
    path.iter()
        .try_fold(root, |node, &i| children(node)?.get(i))
}

pub fn get_mut<'a>(root: &'a mut Value, path: &[usize]) -> Option<&'a mut Value> {
    path.iter()
        .try_fold(root, |node, &i| children_mut(node)?.get_mut(i))
}

pub fn new_widget(name: &str) -> Value {
    json!({ "widget": name })
}

/// Removes the node at `path` (not the root).
pub fn remove(root: &mut Value, path: &[usize]) -> Option<Value> {
    let (&last, parent) = path.split_last()?;
    let list = children_mut(get_mut(root, parent)?)?;
    (last < list.len()).then(|| list.remove(last))
}

/// Number of widgets in the tree.
pub fn widget_count(node: &Value) -> usize {
    match children(node) {
        Some(children) => children.iter().map(widget_count).sum(),
        None => usize::from(node["widget"].is_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_reach_nodes_and_remove_takes_them_out() {
        let mut t = json!({ "column": [
            { "widget": "mouse-movement" },
            { "row": [ { "widget": "keyboard" }, { "widget": "mouse" } ] },
        ]});
        assert_eq!(get(&t, &[1, 1]).unwrap()["widget"], "mouse");
        assert!(get(&t, &[1, 5]).is_none());
        assert!(get(&t, &[0, 0]).is_none(), "widgets have no children");
        assert_eq!(widget_count(&t), 3);
        assert_eq!(remove(&mut t, &[1, 0]).unwrap()["widget"], "keyboard");
        assert_eq!(widget_count(&t), 2);
        assert!(remove(&mut t, &[]).is_none(), "root stays");
    }
}
