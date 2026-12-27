//! "My styles" on the Styles page: a look saved as `styles/<name>.toml`, editable by hand, shareable,
//! and applied like a built-in one. A profile gets a copy of the options, so it works without the file.

use crate::lang::t;
use egui::{RichText, Ui};
use serde_json::{Map, Value, json};

use super::studio::Studio;
use super::styles::{StylesState, each, style_tile};
use super::{BODY, DANGER, S2, S3, SMALL, muted, primary, semibold};
use crate::profile::style::{self, Preset};
use crate::ui::host::{Command, name_problem};
use crate::ui::schema::FieldSpec;

/// A file's name and what it holds, or why it can't be read.
pub type StyleFile = (String, Result<Value, String>);

/// Looks the option list doesn't show: a drawn key outline and a mouse drawing.
pub(super) const DRAWN: [&str; 4] = ["points", "svg", "keys", "buttons"];

/// Gives every `widget` in the profile this look, dropping the one it had.
pub(super) fn apply(
    profile: &mut Value,
    widget: &str,
    look: &Map<String, Value>,
    specs: &[FieldSpec],
) {
    let look = looks(&Value::Object(look.clone()), widget, specs);
    each(&mut profile["layout"], widget, &mut |node| {
        node.remove("style");
        for key in specs.iter().map(|s| s.key.as_str()).chain(DRAWN) {
            node.remove(key);
        }
        node.extend(look.clone());
    });
}

/// The widget table a style file stands for, cut down to looks: `style` and the style's options.
fn looks(file: &Value, widget: &str, specs: &[FieldSpec]) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("widget".into(), widget.into());
    let keys = std::iter::once("style")
        .chain(specs.iter().map(|s| s.key.as_str()))
        .chain(DRAWN);
    for key in keys {
        if let Some(v) = file.get(key) {
            out.insert(key.to_owned(), v.clone());
        }
    }
    out
}

/// Which card the widget's look is: the profile only remembers the options, so they are compared.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Chosen {
    /// The preset in `style`, fine-tuned or not.
    Preset,
    /// The user's style with this name.
    Mine(String),
    /// A drawn look that matches no saved file.
    Custom,
}

pub(super) fn chosen<P: Preset>(
    node: &Map<String, Value>,
    files: &[StyleFile],
    specs: &[FieldSpec],
) -> Chosen {
    // A bare `style = "..."` is the preset itself, even if a file repeats it.
    let tuned = specs
        .iter()
        .map(|s| s.key.as_str())
        .chain(DRAWN)
        .any(|key| node.contains_key(key));
    if !tuned {
        return Chosen::Preset;
    }
    // Whole looks, so `8` and `8.0` or a color written with and without alpha are equal.
    let look = |node: &Map<String, Value>| -> Option<Value> {
        let mut table: toml::Table = serde_json::from_value(Value::Object(node.clone())).ok()?;
        table.retain(|key, _| {
            key == "style"
                || DRAWN.iter().any(|d| **d == *key)
                || specs.iter().any(|s| s.key == *key)
        });
        let (_, look) = style::take::<P>(&mut table).ok()?;
        serde_json::to_value(look).ok()
    };
    let current = look(node);
    let mine = files.iter().find(|(_, file)| {
        file.as_ref().ok().is_some_and(|file| {
            file["widget"] == node.get("widget").cloned().unwrap_or_default()
                && file.as_object().and_then(look) == current
        })
    });
    match mine {
        Some((name, _)) => Chosen::Mine(name.clone()),
        None if DRAWN.iter().any(|key| node.contains_key(*key)) => Chosen::Custom,
        None => Chosen::Preset,
    }
}

/// The one-widget profile a card renders.
pub(super) fn card_profile(file: &Value) -> Value {
    let mut node = file.clone();
    if node["widget"] == "keyboard"
        && let Some(map) = node.as_object_mut()
    {
        map.insert("hidden_keys".into(), json!(StylesState::card_hidden_keys()));
    }
    json!({ "opacity": 1.0, "scale": 1.0, "layout": { "row": [node] } })
}

pub(super) fn card_key(name: &str, file: &Value) -> String {
    format!("my/{name}/{file}")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn section(
    ui: &mut Ui,
    state: &mut StylesState,
    profile: &mut Value,
    widget: &str,
    specs: &[FieldSpec],
    columns: usize,
    commands: &mut Vec<Command>,
    chosen: &Chosen,
) {
    ui.add_space(S3);
    ui.label(semibold(t("My styles"), BODY));
    ui.label(
        muted(t("Each one is a CSS file you can edit or share. Save the tuned style, or make your own from nothing."))
            .size(SMALL),
    );
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        if ui.add(primary(t("New from scratch"))).clicked() {
            state.studio = Some(Studio::scratch(widget));
        }
        if ui.button(t("Import CSS…")).clicked() {
            commands.push(Command::ImportStyle);
        }
        if ui.button(t("Open folder")).clicked() {
            commands.push(Command::OpenStylesFolder);
        }
    });
    ui.add_space(S2);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .hint_text(t("Name"))
                .desired_width(180.0),
        );
        let name = state.name.trim().to_owned();
        let problem = name_problem(&name);
        if ui
            .add_enabled(problem.is_none(), egui::Button::new(t("Save as my style")))
            .on_disabled_hover_text(problem.unwrap_or_default())
            .clicked()
            && let Some(node) = super::styles::first(&profile["layout"], widget)
        {
            let node = looks(&Value::Object(node.clone()), widget, specs);
            commands.push(Command::SaveStyle {
                name,
                node: Value::Object(node),
            });
            state.name.clear();
        }
    });
    ui.add_space(S2);

    let mine: Vec<&StyleFile> = state
        .files
        .iter()
        .filter(|(_, file)| file.as_ref().map_or(true, |f| f["widget"] == widget))
        .collect();
    let mut picked = None;
    let mut edit = None;
    for row in mine.chunks(columns) {
        ui.columns(columns, |cols| {
            for (ui, (name, file)) in cols.iter_mut().zip(row) {
                match file {
                    Ok(file) => {
                        let image = state.cards.get(&card_key(name, file));
                        let works = matches!(image, Some(Ok(_)));
                        let selected = *chosen == Chosen::Mine(name.clone());
                        if style_tile(ui, selected, name, t("Your style"), image) && works {
                            picked = file.as_object().cloned();
                        }
                    }
                    Err(e) => {
                        ui.label(semibold(name, BODY));
                        ui.label(RichText::new(e).color(DANGER).size(SMALL));
                    }
                }
                ui.horizontal(|ui| {
                    if let Ok(Value::Object(file)) = file
                        && ui.button(t("Edit")).clicked()
                    {
                        edit = Some((
                            looks(&Value::Object(file.clone()), widget, specs),
                            name.clone(),
                        ));
                    }
                    if ui.button(t("Edit file")).clicked() {
                        commands.push(Command::EditStyle(name.clone()));
                    }
                    if ui.button(t("Delete")).clicked() {
                        commands.push(Command::DeleteStyle(name.clone()));
                    }
                });
            }
        });
        ui.add_space(S2);
    }

    if let Some((node, name)) = edit {
        state.studio = Some(Studio::new(node, name));
    }
    if let Some(look) = picked {
        apply(profile, widget, &look, specs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_applied_file_is_the_chosen_card() {
        use crate::profile::style::KeyboardStyle;
        let forms = crate::ui::schema::Forms::build();
        let specs = forms.style("keyboard").unwrap();
        let file = json!({
            "widget": "keyboard", "style": "neon",
            "outline_color": [1, 2, 3, 255], "glow_size": 8.0,
        });
        let files = vec![("Mine".to_owned(), Ok(file))];
        let pick = |node: Value| chosen::<KeyboardStyle>(node.as_object().unwrap(), &files, specs);
        // As the profile holds it after a save: integers, no alpha, other options around.
        let applied = json!({
            "widget": "keyboard", "style": "neon", "outline_color": [1, 2, 3],
            "glow_size": 8, "hidden_keys": ["KeyW"],
        });
        assert_eq!(pick(applied), Chosen::Mine("Mine".into()));
        assert_eq!(
            pick(json!({ "widget": "keyboard", "style": "neon" })),
            Chosen::Preset
        );
        let tuned = json!({ "widget": "keyboard", "style": "neon", "glow_size": 3 });
        assert_eq!(pick(tuned), Chosen::Preset);
        let drawn = json!({ "widget": "keyboard", "points": [[0, 0], [100, 0], [50, 100]] });
        assert_eq!(pick(drawn), Chosen::Custom);
    }

    #[test]
    fn a_style_file_only_changes_looks() {
        let specs = [FieldSpec {
            key: "outline_color".into(),
            ..crate::ui::schema::Forms::build().style("keyboard").unwrap()[0].clone()
        }];
        let file = json!({
            "widget": "keyboard", "style": "neon", "outline_color": [1, 2, 3],
            "hidden_keys": ["KeyW"], "at": [5, 5],
        });
        assert_eq!(
            Value::Object(looks(&file, "keyboard", &specs)),
            json!({ "widget": "keyboard", "style": "neon", "outline_color": [1, 2, 3] })
        );
    }
}
