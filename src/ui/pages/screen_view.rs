//! Editing one screen at a time. The editor gets a profile holding only what that screen shows, with
//! the screen's own settings in place; what changes there is written back for that screen alone.
//!
//! In the profile: a widget lists its monitors in `screens`, keeps what another monitor does
//! differently in `screen."1"`, and `monitors."1"` does the same for placement.

use crate::lang::t;
use crate::tr;
use egui::Ui;
use serde_json::{Map, Value, json};

use super::{MUTED, S2, S3, SMALL, segmented};
use crate::ui::host::HostView;
use crate::ui::tree;

const PLACEMENT: [&str; 5] = ["anchor", "offset", "scale", "opacity", "highlight_opacity"];

pub fn main_monitor(profile: &Value) -> usize {
    profile["monitor"].as_u64().unwrap_or(0) as usize
}

fn listed(node: &Value, main: usize) -> Vec<usize> {
    match node["screens"].as_array() {
        Some(list) => list
            .iter()
            .filter_map(|v| v.as_u64().map(|v| v as usize))
            .collect(),
        None => vec![main],
    }
}

/// `screens = [main]` is what a widget does anyway, so it isn't written.
fn set_listed(node: &mut Value, main: usize, mut list: Vec<usize>) {
    list.sort_unstable();
    list.dedup();
    let Some(map) = node.as_object_mut() else {
        return;
    };
    if list == [main] {
        map.remove("screens");
    } else {
        map.insert("screens".into(), json!(list));
    }
}

/// The options that describe the widget itself, not where it appears.
fn settings(node: &Value) -> Map<String, Value> {
    let mut map = node.as_object().cloned().unwrap_or_default();
    for key in ["screens", "screen", "_from"] {
        map.remove(key);
    }
    map
}

/// Paths of the widgets, in the order the scene builds them.
fn paths(layout: &Value) -> Vec<Vec<usize>> {
    fn walk(node: &Value, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        match tree::children(node) {
            Some(children) => {
                for (i, child) in children.iter().enumerate() {
                    path.push(i);
                    walk(child, path, out);
                    path.pop();
                }
            }
            None if node.get("widget").is_some() => out.push(path.clone()),
            None => {}
        }
    }
    let mut out = Vec::new();
    walk(layout, &mut Vec::new(), &mut out);
    out
}

/// Whether editing `monitor` needs a view of its own; if not, the profile is edited as it is.
pub fn needs_view(profile: &Value, monitor: usize) -> bool {
    let main = main_monitor(profile);
    monitor != main
        || paths(&profile["layout"]).iter().any(|p| {
            tree::get(&profile["layout"], p).is_some_and(|n| !listed(n, main).contains(&main))
        })
}

/// What `monitor` shows, as a profile of its own.
pub fn view(profile: &Value, monitor: usize) -> Value {
    fn filter(node: &Value, monitor: usize, main: usize, next: &mut usize) -> Option<Value> {
        if let Some(children) = tree::children(node) {
            let kept: Vec<Value> = children
                .iter()
                .filter_map(|c| filter(c, monitor, main, next))
                .collect();
            let mut out = node.clone();
            *tree::children_mut(&mut out)? = kept;
            return Some(out);
        }
        let from = *next;
        *next += 1;
        if !listed(node, main).contains(&monitor) {
            return None;
        }
        let own = &node["screen"][monitor.to_string()];
        let mut map = match own.as_object() {
            Some(own) if monitor != main => {
                let mut map = own.clone();
                map.insert("widget".into(), node["widget"].clone());
                map
            }
            _ => settings(node),
        };
        if let Some(screens) = node.get("screens") {
            map.insert("screens".into(), screens.clone());
        }
        map.insert("_from".into(), from.into());
        Some(Value::Object(map))
    }

    let main = main_monitor(profile);
    let mut out = profile.clone();
    let layout = filter(&profile["layout"], monitor, main, &mut 0)
        .unwrap_or_else(|| json!({ "column": [] }));
    let Some(map) = out.as_object_mut() else {
        return out;
    };
    map.insert("layout".into(), layout);
    let there = map.remove("monitors");
    if monitor != main {
        map.insert("monitor".into(), monitor.into());
        if let Some(own) = there
            .as_ref()
            .and_then(|m| m[monitor.to_string()].as_object())
        {
            map.extend(own.clone());
        }
    }
    out
}

/// Writes what turned `before` (a view of `monitor`) into `after` back into `profile`.
pub fn merge(profile: &mut Value, monitor: usize, before: &Value, after: &Value) {
    if before == after {
        return;
    }
    let main = main_monitor(profile);
    let key = monitor.to_string();
    merge_placement(profile, monitor, main, before, after);

    let widgets = |view: &Value| -> Vec<Value> {
        paths(&view["layout"])
            .iter()
            .filter_map(|p| tree::get(&view["layout"], p).cloned())
            .collect()
    };
    let (was, is) = (widgets(before), widgets(after));
    let base = paths(&profile["layout"]);
    let from = |n: &Value| n["_from"].as_u64().map(|v| v as usize);
    let mut gone = Vec::new();

    for old in &was {
        let Some(i) = from(old) else { continue };
        let Some(node) = base
            .get(i)
            .and_then(|p| tree::get_mut(&mut profile["layout"], p))
        else {
            continue;
        };
        let Some(new) = is.iter().find(|n| from(n) == Some(i)) else {
            // Removed here: it stays on the other screens it is on.
            let mut list = listed(node, main);
            list.retain(|m| *m != monitor);
            if list.is_empty() {
                gone.push(i);
                continue;
            }
            set_listed(node, main, list);
            if let Some(own) = node.get_mut("screen").and_then(Value::as_object_mut) {
                own.remove(&key);
            }
            continue;
        };
        if new["screens"] != old["screens"] {
            let list = match new.get("screens") {
                Some(_) => listed(new, main),
                None => vec![main],
            };
            set_listed(node, main, list);
        }
        if settings(new) == settings(old) {
            continue;
        }
        let Some(map) = node.as_object_mut() else {
            continue;
        };
        if monitor == main {
            map.retain(|k, _| k == "screens" || k == "screen");
            map.extend(settings(new));
        } else {
            let mut own = settings(new);
            own.remove("widget");
            let table = map.entry("screen").or_insert_with(|| json!({}));
            if let Some(table) = table.as_object_mut() {
                table.insert(key.clone(), Value::Object(own));
            }
        }
    }

    // New here, or brought back by undo.
    for new in &is {
        let known = from(new).is_some_and(|i| was.iter().any(|w| from(w) == Some(i)));
        if known {
            continue;
        }
        let back = from(new).and_then(|i| base.get(i)).filter(|p| {
            tree::get(&profile["layout"], p).is_some_and(|n| {
                n["widget"] == new["widget"] && !listed(n, main).contains(&monitor)
            })
        });
        if let Some(path) = back {
            if let Some(node) = tree::get_mut(&mut profile["layout"], path) {
                let mut list = listed(node, main);
                list.push(monitor);
                set_listed(node, main, list);
            }
            continue;
        }
        let mut node = Value::Object(settings(new));
        set_listed(&mut node, main, vec![monitor]);
        let layout = &mut profile["layout"];
        if tree::children(layout).is_none() {
            let only = layout.take();
            *layout = json!({ "column": [only] });
        }
        if let Some(list) = tree::children_mut(layout) {
            list.push(node);
        }
    }

    gone.sort_unstable_by(|a, b| b.cmp(a));
    for i in gone {
        if let Some(path) = base.get(i) {
            if path.is_empty() {
                profile["layout"] = json!({ "column": [] });
            } else {
                tree::remove(&mut profile["layout"], path);
            }
        }
    }
}

fn merge_placement(
    profile: &mut Value,
    monitor: usize,
    main: usize,
    before: &Value,
    after: &Value,
) {
    let Some(map) = profile.as_object_mut() else {
        return;
    };
    for option in PLACEMENT.into_iter().chain(["gap", "monitor", "name"]) {
        let new = after.get(option);
        if new == before.get(option) {
            continue;
        }
        let own = monitor != main && PLACEMENT.contains(&option);
        if monitor != main && option == "monitor" {
            continue;
        }
        let target = if own {
            let all = map.entry("monitors").or_insert_with(|| json!({}));
            let Some(all) = all.as_object_mut() else {
                continue;
            };
            let entry = all.entry(monitor.to_string()).or_insert_with(|| json!({}));
            let Some(entry) = entry.as_object_mut() else {
                continue;
            };
            entry
        } else {
            &mut *map
        };
        match new {
            Some(value) => target.insert(option.to_owned(), value.clone()),
            None => target.remove(option),
        };
    }
}

/// Drops everything `monitor` does differently.
fn reset(profile: &mut Value, monitor: usize) {
    let key = monitor.to_string();
    for path in paths(&profile["layout"]) {
        if let Some(own) = tree::get_mut(&mut profile["layout"], &path)
            .and_then(|n| n.get_mut("screen"))
            .and_then(Value::as_object_mut)
        {
            own.remove(&key);
        }
    }
    if let Some(all) = profile.get_mut("monitors").and_then(Value::as_object_mut) {
        all.remove(&key);
    }
}

/// The screen switch above an editor. `screen` is the one being edited, `None` = the main one.
/// Returns the monitor to edit; nothing shows with a single monitor.
pub fn bar(ui: &mut Ui, screen: &mut Option<usize>, profile: &mut Value, host: &HostView) -> usize {
    let main = main_monitor(profile);
    let count = host.monitors.len();
    let mut current = screen.filter(|m| *m < count).unwrap_or(main);
    if count < 2 {
        *screen = None;
        return main;
    }
    let names: Vec<String> = (0..count)
        .map(|i| {
            if i == main {
                tr!("Screen {} (main)", i + 1)
            } else {
                tr!("Screen {}", i + 1)
            }
        })
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.horizontal_wrapped(|ui| {
        segmented(ui, &mut current, &names);
        ui.add_space(S3);
        if current == main {
            ui.label(
                egui::RichText::new(t("What you change here is what every screen starts from."))
                    .color(MUTED)
                    .size(SMALL),
            );
        } else {
            ui.label(
                egui::RichText::new(t("Changes here stay on this screen."))
                    .color(MUTED)
                    .size(SMALL),
            );
            let own = view(profile, current) != view(&stripped(profile, current), current);
            if ui
                .add_enabled(own, egui::Button::new(t("Same as main screen")))
                .clicked()
            {
                reset(profile, current);
            }
        }
    });
    if current != main && paths(&view(profile, current)["layout"]).is_empty() {
        ui.add_space(S2);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!(
                "Screen {} is empty. Add widgets with + Add, or",
                current + 1
            ));
            if ui.button(t("show the same as the main screen")).clicked() {
                copy_main(profile, current);
            }
        });
    }
    ui.add_space(S2);
    *screen = (current != main).then_some(current);
    current
}

/// Puts every widget of the main screen on `monitor` too.
fn copy_main(profile: &mut Value, monitor: usize) {
    let main = main_monitor(profile);
    for path in paths(&profile["layout"]) {
        if let Some(node) = tree::get_mut(&mut profile["layout"], &path) {
            let mut list = listed(node, main);
            if list.contains(&main) {
                list.push(monitor);
                set_listed(node, main, list);
            }
        }
    }
}

fn stripped(profile: &Value, monitor: usize) -> Value {
    let mut out = profile.clone();
    reset(&mut out, monitor);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Value {
        json!({ "monitor": 0, "scale": 1.0, "layout": { "row": [
            { "widget": "keyboard", "screens": [0, 1] },
            { "widget": "mouse" },
        ]}})
    }

    /// Edits `monitor`'s view and writes it back.
    fn edit(profile: &mut Value, monitor: usize, change: impl FnOnce(&mut Value)) {
        let before = view(profile, monitor);
        let mut after = before.clone();
        change(&mut after);
        merge(profile, monitor, &before, &after);
    }

    #[test]
    fn a_screen_shows_its_widgets_and_keeps_its_own_changes() {
        let mut p = profile();
        assert!(!needs_view(&p, 0));
        let second = view(&p, 1);
        assert_eq!(second["layout"]["row"].as_array().unwrap().len(), 1);
        assert_eq!(second["monitor"], 1);

        edit(&mut p, 1, |v| {
            v["layout"]["row"][0]["style"] = "neon".into();
            v["scale"] = json!(2.0);
        });
        assert_eq!(
            p["layout"]["row"][0]["screen"]["1"],
            json!({ "style": "neon" })
        );
        assert_eq!(
            p["layout"]["row"][0].get("style"),
            None,
            "main keeps its look"
        );
        assert_eq!(p["monitors"]["1"], json!({ "scale": 2.0 }));
        assert_eq!(p["scale"], 1.0);
        assert_eq!(view(&p, 1)["layout"]["row"][0]["style"], "neon");
        assert_eq!(view(&p, 1)["scale"], 2.0);

        reset(&mut p, 1);
        assert_eq!(view(&p, 1)["layout"]["row"][0].get("style"), None);
        assert_eq!(view(&p, 1)["scale"], 1.0);
    }

    #[test]
    fn adding_and_deleting_touch_only_the_edited_screen() {
        let mut p = profile();
        edit(&mut p, 1, |v| {
            let list = v["layout"]["row"].as_array_mut().unwrap();
            list.push(json!({ "widget": "gamepad" }));
        });
        assert_eq!(
            p["layout"]["row"][2],
            json!({ "widget": "gamepad", "screens": [1] })
        );

        // The keyboard leaves screen 2 but stays on the main one.
        edit(&mut p, 1, |v| {
            v["layout"]["row"].as_array_mut().unwrap().remove(0);
        });
        assert_eq!(p["layout"]["row"][0], json!({ "widget": "keyboard" }));

        // A widget that was only there is gone altogether.
        edit(&mut p, 1, |v| {
            v["layout"]["row"].as_array_mut().unwrap().clear();
        });
        assert_eq!(p["layout"]["row"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn an_empty_screen_can_copy_the_main_one() {
        let mut p =
            json!({ "layout": { "row": [{ "widget": "keyboard" }, { "widget": "mouse" }] } });
        assert!(paths(&view(&p, 1)["layout"]).is_empty());
        copy_main(&mut p, 1);
        assert_eq!(paths(&view(&p, 1)["layout"]).len(), 2);
        assert_eq!(p["layout"]["row"][0]["screens"], json!([0, 1]));
    }

    #[test]
    fn ticking_screens_on_a_widget_is_written() {
        let mut p = profile();
        edit(&mut p, 1, |v| v["layout"]["row"][0]["screens"] = json!([1]));
        assert_eq!(p["layout"]["row"][0]["screens"], json!([1]));
        assert!(
            needs_view(&p, 0),
            "the main screen no longer shows everything"
        );
        assert_eq!(view(&p, 0)["layout"]["row"].as_array().unwrap().len(), 1);
        edit(&mut p, 0, |v| v["layout"]["row"][0]["size"] = json!(1.5));
        assert_eq!(
            p["layout"]["row"][1]["size"], 1.5,
            "the mouse, not the hidden keyboard"
        );
    }
}
