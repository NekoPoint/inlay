//! Styles page: the keyboard and mouse looks as cards drawn by the overlay's own renderer,
//! picked separately, then fine-tuned. Edits go to the working copy, so the overlay shows them before saving.

use std::collections::HashMap;

use egui::{Align, Color32, ColorImage, Layout, RichText, TextureHandle, TextureOptions, Ui};
use serde_json::{Map, Value, json};

use super::fields::form;
use super::{
    ACCENT, AppUi, BODY, DANGER, HEADING, ICON, MUTED, R_CONTROL, S2, S3, S4, S5, SMALL, STAGE,
    card, glyph, hairline, icon, muted, page_header, primary, segmented, semibold, tile,
};
use crate::profile::style::{KeyboardStyle, MouseStyle, Preset};
use crate::ui::host::{Command, Outcome, Reply};
use crate::ui::schema::FieldSpec;
use crate::ui::tree;

/// Keys on the keyboard cards: enough for shape and the held W, D and Shift of the sample input.
const CARD_KEYS: [&str; 11] = [
    "Tab",
    "KeyQ",
    "KeyW",
    "KeyE",
    "CapsLock",
    "KeyA",
    "KeyS",
    "KeyD",
    "ShiftLeft",
    "KeyZ",
    "KeyX",
];
const INSPECTOR_WIDTH: f32 = 420.0;
const TILE_MIN: f32 = 220.0;
const STAGE_HEIGHT: f32 = 132.0;

#[derive(Default)]
pub struct StylesState {
    /// The Mouse tab is open, not Keyboard.
    mouse: bool,
    requested: bool,
    /// Card renders on their way, by `widget/style`.
    waiting: Vec<(String, Value)>,
    arrived: Vec<(String, Result<ColorImage, String>)>,
    cards: HashMap<String, Result<TextureHandle, String>>,
}

impl StylesState {
    /// Takes the result of a card render; false when the render was not a card's.
    pub fn on_result(&mut self, profile: &Value, outcome: &Outcome) -> bool {
        let Some(i) = self.waiting.iter().position(|(_, p)| p == profile) else {
            return false;
        };
        let (key, _) = self.waiting.swap_remove(i);
        let image = match outcome {
            Ok(Reply::Image(pixmap)) => Ok(ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            )),
            Ok(_) => return true,
            Err(e) => Err(e.clone()),
        };
        self.arrived.push((key, image));
        true
    }

    fn request(&mut self, commands: &mut Vec<Command>) {
        if std::mem::replace(&mut self.requested, true) {
            return;
        }
        let hidden: Vec<String> = crate::widgets::keyboard::layout_info(Default::default())
            .keys
            .into_iter()
            .map(|k| k.name)
            .filter(|name| !CARD_KEYS.contains(&name.as_str()))
            .collect();
        let mut add = |widget: &str, style: &str, extra: Value| {
            let mut node = json!({ "widget": widget, "style": style });
            if let (Some(node), Value::Object(extra)) = (node.as_object_mut(), extra) {
                node.extend(extra);
            }
            let profile = json!({ "opacity": 1.0, "scale": 1.0, "layout": { "row": [node] } });
            self.waiting
                .push((format!("{widget}/{style}"), profile.clone()));
            commands.push(Command::Render {
                profile,
                sample: true,
            });
        };
        for p in KeyboardStyle::ALL {
            add(
                "keyboard",
                &id(*p),
                json!({ "hidden_keys": hidden, "hide_mode": "crop" }),
            );
        }
        for p in MouseStyle::ALL {
            add("mouse", &id(*p), json!({}));
        }
    }

    fn upload(&mut self, ui: &Ui) {
        for (key, image) in self.arrived.drain(..) {
            let texture = image.map(|image| {
                ui.ctx()
                    .load_texture(format!("style-{key}"), image, TextureOptions::LINEAR)
            });
            self.cards.insert(key, texture);
        }
    }
}

impl AppUi {
    pub(super) fn styles(&mut self, ui: &mut Ui) {
        self.styles.request(&mut self.commands);
        self.styles.upload(ui);
        let Some(mut profile) = self.profile.take() else {
            page_header(ui, "Styles", |_| {});
            ui.label(muted(
                "Open or create a profile on the Profiles page first.",
            ));
            return;
        };

        let dirty = self.dirty_with(&profile);
        let name = self.selected.clone().unwrap_or_default();
        page_header(ui, "Styles", |ui| {
            if dirty {
                if ui.add(primary("Save")).clicked() {
                    self.profile = Some(profile.clone());
                    self.save();
                }
                if ui.button("Discard").clicked() {
                    profile = self.saved.clone();
                }
                ui.label(muted("Unsaved · showing on the overlay").size(SMALL));
            } else {
                ui.label(muted(format!("Profile \"{name}\"")).size(SMALL));
            }
        });

        let keyboard = current::<KeyboardStyle>(&profile, "keyboard").map(|p| p.name());
        let mouse = current::<MouseStyle>(&profile, "mouse").map(|p| p.name());
        let tab = |kind: &str, style: Option<&str>| match style {
            Some(style) => format!("{kind} · {style}"),
            None => kind.to_owned(),
        };
        let mut index = usize::from(self.styles.mouse);
        if segmented(
            ui,
            &mut index,
            &[&tab("Keyboard", keyboard), &tab("Mouse", mouse)],
        ) {
            self.styles.mouse = index == 1;
        }
        ui.add_space(S4);

        let cards = &self.styles.cards;
        if self.styles.mouse {
            section::<MouseStyle>(ui, cards, &mut profile, "mouse", self.forms.style("mouse"));
        } else {
            section::<KeyboardStyle>(
                ui,
                cards,
                &mut profile,
                "keyboard",
                self.forms.style("keyboard"),
            );
        }
        self.profile = Some(profile);
    }

    fn dirty_with(&self, profile: &Value) -> bool {
        *profile != self.saved
    }
}

fn current<P: Preset>(profile: &Value, widget: &str) -> Option<P> {
    let node = first(&profile["layout"], widget)?;
    Some(
        node.get("style")
            .and_then(|s| serde_json::from_value(s.clone()).ok())
            .unwrap_or_default(),
    )
}

/// The gallery of `P`'s looks, with the inspector for the current one beside it.
fn section<P: Preset>(
    ui: &mut Ui,
    cards: &HashMap<String, Result<TextureHandle, String>>,
    profile: &mut Value,
    widget: &str,
    specs: Option<&[FieldSpec]>,
) {
    let Some(current) = current::<P>(profile, widget) else {
        card(ui, "", |ui| {
            ui.label(muted(format!(
                "This profile has no {widget}; add one on the Profiles page to style it."
            )));
        });
        return;
    };
    let mut node = first(&profile["layout"], widget)
        .cloned()
        .unwrap_or_default();
    let width = ui.available_width();
    let side = width >= INSPECTOR_WIDTH + S5 + 2.0 * TILE_MIN;
    let gallery_width = if side {
        width - INSPECTOR_WIDTH - S5
    } else {
        width
    };
    let columns = ((gallery_width + S3) / (TILE_MIN + S3))
        .floor()
        .clamp(1.0, 3.0) as usize;

    let mut picked = None;
    let mut gallery = |ui: &mut Ui| {
        ui.set_width(gallery_width);
        for row in P::ALL.chunks(columns) {
            ui.columns(columns, |cols| {
                for (col, p) in cols.iter_mut().zip(row) {
                    let image = cards.get(&format!("{widget}/{}", id(*p)));
                    if style_tile(col, *p == current, p.name(), p.about(), image) {
                        picked = Some(*p);
                    }
                }
            });
            ui.add_space(S3 - S2);
        }
    };
    let before = node.clone();
    if side {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S5;
            ui.vertical(&mut gallery);
            ui.vertical(|ui| {
                ui.set_width(INSPECTOR_WIDTH);
                inspector(ui, current, specs, &mut node);
            });
        });
    } else {
        ui.vertical(&mut gallery);
        ui.add_space(S3);
        inspector(ui, current, specs, &mut node);
    }

    let Some(specs) = specs else { return };
    if let Some(p) = picked.filter(|p| *p != current) {
        // A new style starts clean: the old fine-tuning was made for another look.
        each(&mut profile["layout"], widget, &mut |node| {
            node.insert("style".to_owned(), Value::String(id(p)));
            for spec in specs {
                node.remove(&spec.key);
            }
        });
    } else if node != before {
        each(&mut profile["layout"], widget, &mut |other| {
            for spec in specs {
                match node.get(&spec.key) {
                    Some(v) => other.insert(spec.key.clone(), v.clone()),
                    None => other.remove(&spec.key),
                };
            }
        });
    }
}

/// Fine-tuning of the picked look; every option starts at the style's own value.
fn inspector<P: Preset>(
    ui: &mut Ui,
    current: P,
    specs: Option<&[FieldSpec]>,
    node: &mut Map<String, Value>,
) {
    card(ui, "", |ui| {
        ui.spacing_mut().combo_width = 140.0;
        ui.spacing_mut().slider_width = 90.0;
        ui.label(semibold(current.name(), HEADING + 3.0));
        ui.label(muted(current.about()).size(SMALL));
        let Some(specs) = specs else { return };
        ui.add_space(S2);
        hairline(ui);
        ui.add_space(S3);
        let look = serde_json::to_value(current.look()).unwrap_or_default();
        let specs: Vec<FieldSpec> = specs
            .iter()
            .map(|s| FieldSpec {
                default: look.get(&s.key).cloned(),
                ..s.clone()
            })
            .collect();
        let widget = node
            .get("widget")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        form(ui, format!("style-{widget}"), &specs, node, |_| None);
        ui.add_space(S2);
        ui.label(muted("↺ returns an option to the style's value.").size(SMALL));
    });
}

/// A style card; true when clicked.
fn style_tile(
    ui: &mut Ui,
    selected: bool,
    name: &str,
    about: &str,
    image: Option<&Result<TextureHandle, String>>,
) -> bool {
    tile(ui, selected, |ui| {
        ui.set_width(ui.available_width());
        let width = ui.available_width();
        let (stage, _) =
            ui.allocate_exact_size(egui::vec2(width, STAGE_HEIGHT), egui::Sense::hover());
        ui.painter().rect_filled(stage, R_CONTROL, STAGE);
        match image {
            Some(Ok(texture)) => {
                let size = texture.size_vec2();
                let fit = ((width - S4) / size.x)
                    .min((STAGE_HEIGHT - S4) / size.y)
                    .min(1.0);
                let rect = egui::Rect::from_center_size(stage.center(), size * fit);
                egui::Image::new(texture).paint_at(ui, rect);
            }
            Some(Err(e)) => {
                ui.put(
                    stage.shrink(S2),
                    egui::Label::new(RichText::new(e).color(DANGER).size(SMALL)),
                );
            }
            None => {
                ui.put(
                    egui::Rect::from_center_size(stage.center(), egui::vec2(S4, S4)),
                    egui::Spinner::new(),
                );
            }
        }
        ui.add_space(S2);
        ui.horizontal(|ui| {
            let heading = semibold(name, BODY);
            ui.add(
                egui::Label::new(if selected {
                    heading.color(Color32::WHITE)
                } else {
                    heading
                })
                .selectable(false),
            );
            if selected {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(glyph(icon::CHECK, ICON - 2.0, ACCENT));
                });
            }
        });
        // Two lines for every card, so a row of cards keeps one height.
        let height = 2.0
            * ui.text_style_height(&egui::TextStyle::Small)
                .max(SMALL * 1.35);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_min_height(height);
                ui.add(
                    egui::Label::new(RichText::new(about).size(SMALL).color(MUTED))
                        .selectable(false)
                        .wrap(),
                );
            },
        );
    })
}

fn id(preset: impl Preset) -> String {
    serde_json::to_value(preset)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn first<'a>(node: &'a Value, widget: &str) -> Option<&'a Map<String, Value>> {
    if node["widget"] == widget {
        return node.as_object();
    }
    tree::children(node)?.iter().find_map(|c| first(c, widget))
}

fn each(node: &mut Value, widget: &str, f: &mut impl FnMut(&mut Map<String, Value>)) {
    if node["widget"] == widget {
        if let Some(map) = node.as_object_mut() {
            f(map);
        }
        return;
    }
    for child in tree::children_mut(node).into_iter().flatten() {
        each(child, widget, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_reach_every_widget_of_the_kind() {
        let mut layout = json!({ "column": [
            { "widget": "keyboard", "key_size": 60 },
            { "row": [{ "widget": "mouse" }, { "widget": "keyboard" }] },
        ]});
        each(&mut layout, "keyboard", &mut |node| {
            node.insert("style".into(), "neon".into());
            node.remove("key_size");
        });
        assert_eq!(
            layout["column"][0],
            json!({ "widget": "keyboard", "style": "neon" })
        );
        assert_eq!(layout["column"][1]["row"][1]["style"], "neon");
        assert!(layout["column"][1]["row"][0].get("style").is_none());
        assert_eq!(first(&layout, "mouse").unwrap()["widget"], "mouse");
        assert_eq!(id(MouseStyle::Gaming), "gaming");
    }
}
