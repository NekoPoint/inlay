//! Pro mode: one key or one mouse button set up on its own. The same forms serve the Styles page and
//! the profile editor's canvas; `node` is a widget table, and only its `keys` / `buttons` change.

use crate::lang::t;
use egui::Ui;
use serde_json::{Map, Value, json};

use super::{HEADING, S2, fields, semibold};
use crate::profile::style::{KeyboardStyle, MouseStyle, PER_KEY, Preset};
use crate::ui::schema::{FieldSpec, Forms};

/// Mouse options one button can have of its own.
const BUTTON_KEYS: [&str; 5] = [
    "body_color",
    "outline_color",
    "pressed_color",
    "released_color",
    "glow",
];

const BUTTONS: [&str; 5] = [
    "Left",
    "Right",
    "Middle (wheel)",
    "Back (side)",
    "Forward (side)",
];

/// Options of `first`; what changes goes to every one of `names`.
pub(super) fn key_form(
    ui: &mut Ui,
    node: &mut Value,
    first: &str,
    names: &[String],
    forms: &Forms,
) {
    let defaults = key_defaults(node, first);
    let specs: Vec<FieldSpec> = forms
        .style("keyboard")
        .unwrap_or_default()
        .iter()
        .filter(|s| PER_KEY.contains(&s.key.as_str()))
        .map(|s| FieldSpec {
            default: defaults.get(&s.key).cloned(),
            ..s.clone()
        })
        .collect();
    let old = node["keys"][first].as_object().cloned().unwrap_or_default();
    let mut own = old.clone();
    ui.horizontal(|ui| {
        ui.label(t("Text"));
        let mut text = own
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let edit = egui::TextEdit::singleline(&mut text)
            .hint_text(t("as printed"))
            .desired_width(150.0);
        if ui.add(edit).changed() {
            if text.is_empty() {
                own.remove("label");
            } else {
                own.insert("label".into(), text.into());
            }
        }
    });
    ui.add_space(S2);
    ui.spacing_mut().combo_width = 110.0;
    ui.spacing_mut().slider_width = 70.0;
    fields::form(ui, ("key", first), &specs, &mut own, |_| None);
    if own != old {
        set_own(node, "keys", names, &old, &own);
    }
    ui.add_space(S2);
    let changed = names.iter().any(|n| node["keys"].get(n).is_some());
    let label = if names.len() > 1 {
        t("Back to the style (these keys)")
    } else {
        t("Back to the style (this key)")
    };
    if ui.add_enabled(changed, egui::Button::new(label)).clicked() {
        clear_own(node, "keys", names);
    }
}

/// A button picker and that button's options.
pub(super) fn button_form(ui: &mut Ui, node: &mut Value, button: &mut usize, forms: &Forms) {
    ui.label(semibold(t("One button"), HEADING));
    egui::ComboBox::from_id_salt("mouse button")
        .selected_text(t(BUTTONS[*button]))
        .show_ui(ui, |ui| {
            for (i, name) in BUTTONS.iter().enumerate() {
                ui.selectable_value(button, i, t(name));
            }
        });
    let id = format!("Mouse{}", *button + 1);
    let preset: MouseStyle = serde_json::from_value(node["style"].clone()).unwrap_or_default();
    let look = serde_json::to_value(preset.look()).unwrap_or_default();
    let specs: Vec<FieldSpec> = forms
        .style("mouse")
        .unwrap_or_default()
        .iter()
        .filter(|s| BUTTON_KEYS.contains(&s.key.as_str()))
        .map(|s| FieldSpec {
            default: node.get(&s.key).or_else(|| look.get(&s.key)).cloned(),
            ..s.clone()
        })
        .collect();
    let old = node["buttons"][&id]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut own = old.clone();
    ui.spacing_mut().slider_width = 70.0;
    fields::form(ui, ("button", &id), &specs, &mut own, |_| None);
    if own != old {
        set_own(node, "buttons", std::slice::from_ref(&id), &old, &own);
    }
    let changed = node["buttons"].get(&id).is_some();
    if ui
        .add_enabled(
            changed,
            egui::Button::new(t("Back to the style (this button)")),
        )
        .clicked()
    {
        clear_own(node, "buttons", std::slice::from_ref(&id));
    }
}

/// What a key looks like before its own options: the style, the widget's changes, the style's own
/// keycap for that key.
pub(super) fn key_defaults(node: &Value, key: &str) -> Value {
    let preset: KeyboardStyle = serde_json::from_value(node["style"].clone()).unwrap_or_default();
    let mut look = serde_json::to_value(preset.look()).unwrap_or_default();
    let preset_key = look["keys"][key].clone();
    for layer in [node, &preset_key] {
        for (option, value) in layer.as_object().into_iter().flatten() {
            if PER_KEY.contains(&option.as_str()) {
                look[option] = value.clone();
            }
        }
    }
    look
}

/// Carries what changed between `old` and `new` to every one of `names` under `node[table]`.
fn set_own(
    node: &mut Value,
    table: &str,
    names: &[String],
    old: &Map<String, Value>,
    new: &Map<String, Value>,
) {
    let Some(node) = node.as_object_mut() else {
        return;
    };
    let entries = node.entry(table).or_insert_with(|| json!({}));
    let options: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        if let Some(entries) = entries.as_object_mut() {
            let entry = entries.entry(name.clone()).or_insert_with(|| json!({}));
            for &option in &options {
                if old.get(option) == new.get(option) {
                    continue;
                }
                match (new.get(option), entry.as_object_mut()) {
                    (Some(value), Some(entry)) => {
                        entry.insert(option.clone(), value.clone());
                    }
                    (None, Some(entry)) => {
                        entry.remove(option);
                    }
                    (_, None) => {}
                }
            }
        }
    }
    drop_empty(node, table);
}

fn clear_own(node: &mut Value, table: &str, names: &[String]) {
    let Some(node) = node.as_object_mut() else {
        return;
    };
    if let Some(entries) = node.get_mut(table).and_then(Value::as_object_mut) {
        for name in names {
            entries.remove(name);
        }
    }
    drop_empty(node, table);
}

/// Leaves no `keys = {}` or empty entry behind in the profile.
fn drop_empty(node: &mut Map<String, Value>, table: &str) {
    let Some(entries) = node.get_mut(table).and_then(Value::as_object_mut) else {
        return;
    };
    entries.retain(|_, v| v.as_object().is_none_or(|o| !o.is_empty()));
    if entries.is_empty() {
        node.remove(table);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_go_to_every_picked_key_and_leave_no_empty_tables() {
        let mut node = json!({ "widget": "keyboard", "keys": { "KeyA": { "bold": true } } });
        let names = ["KeyW".to_owned(), "KeyA".to_owned()];
        let new = json!({ "key_color": [1, 2, 3] });
        set_own(
            &mut node,
            "keys",
            &names,
            &Map::new(),
            new.as_object().unwrap(),
        );
        assert_eq!(node["keys"]["KeyW"]["key_color"], json!([1, 2, 3]));
        assert_eq!(node["keys"]["KeyA"]["bold"], true, "its other options stay");
        clear_own(&mut node, "keys", &names);
        assert_eq!(node, json!({ "widget": "keyboard" }));
    }

    #[test]
    fn a_keys_starting_values_include_the_styles_own_keycap() {
        let node = json!({ "widget": "keyboard", "style": "tangerine", "corner_radius": 3 });
        let look = key_defaults(&node, "Space");
        assert_eq!(look["key_color"], json!([184, 86, 46]));
        assert_eq!(look["corner_radius"], 3, "the widget's own change");
    }
}
