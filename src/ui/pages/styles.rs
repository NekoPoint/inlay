//! Styles page: the keyboard, mouse and gamepad looks as cards drawn by the overlay's own renderer,
//! picked separately, then fine-tuned. Edits go to the working copy, so the overlay shows them before saving.

use crate::lang::t;
use crate::tr;
use std::collections::HashMap;

use egui::{Align, Color32, ColorImage, Layout, RichText, TextureHandle, TextureOptions, Ui};
use serde_json::{Map, Value, json};

use super::arrange::shared_opacity;
use super::fields::form;
use super::my_styles::{self, Chosen, StyleFile};
use super::pro;
use super::screen_view;
use super::studio::{self, Studio};
use super::{
    ACCENT, AppUi, BODY, DANGER, HEADING, ICON, MUTED, R_CONTROL, S1, S2, S3, S4, S5, SMALL, STAGE,
    card, glyph, hairline, icon, muted, page_header, primary, segmented, semibold, tile, toggle,
};
use crate::profile::style::{GamepadStyle, KeyboardStyle, MouseStyle, Preset};
use crate::ui::host::{Command, HostView, Outcome, Reply};
use crate::ui::schema::{FieldSpec, Forms};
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
/// The tabs' widgets.
const TABS: [&str; 3] = ["keyboard", "mouse", "gamepad"];
/// Drawing width on a gamepad card: about what the card shows, so lines stay crisp.
const CARD_PAD_WIDTH: u32 = 340;
const INSPECTOR_WIDTH: f32 = 420.0;
const TILE_MIN: f32 = 220.0;
const STAGE_HEIGHT: f32 = 132.0;

struct Board {
    texture: TextureHandle,
    /// Widget size and each key's rect from its top-left, logical px.
    size: [f32; 2],
    parts: Parts,
}

/// Key names with their rects.
type Parts = Vec<(String, [f32; 4])>;

#[derive(Default)]
pub struct StylesState {
    /// The open tab, an index into `TABS`.
    tab: usize,
    requested: bool,
    /// Card renders on their way, by `widget/style`.
    waiting: Vec<(String, Value)>,
    arrived: Vec<(String, Result<ColorImage, String>)>,
    /// The pro keyboard's drawing, waiting for a frame to upload it.
    drawn: Option<(ColorImage, [f32; 2], Parts)>,
    pub(super) cards: HashMap<String, Result<TextureHandle, String>>,
    pub(super) files: Vec<StyleFile>,
    /// The "Save as my style" box.
    pub(super) name: String,
    focused: bool,
    /// Pro mode: keys and mouse buttons are set up one by one.
    pub(super) pro: bool,
    /// Keys picked on the pro keyboard.
    pub(super) picked: Vec<String>,
    button: usize,
    /// The pro keyboard: what was asked for, and the drawing with where each key sits.
    asked: Option<Value>,
    board: Option<Board>,
    /// The style editor, while it is open.
    pub(super) studio: Option<Studio>,
}

impl StylesState {
    #[cfg(test)]
    pub(super) fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
    }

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

    pub(super) fn card_hidden_keys() -> Vec<String> {
        crate::widgets::keyboard::layout_info(Default::default())
            .keys
            .into_iter()
            .map(|k| k.name)
            .filter(|name| !CARD_KEYS.contains(&name.as_str()))
            .collect()
    }

    /// Takes the drawing of the pro keyboard; false when the render was not ours.
    pub fn on_arranged(&mut self, profile: &Value, outcome: &Outcome) -> bool {
        if self.asked.as_ref() != Some(profile) {
            return false;
        }
        if let Ok(Reply::Arranged { image, placements }) = outcome
            && let Some(widget) = placements.first()
        {
            let size = [image.width() as usize, image.height() as usize];
            let image = ColorImage::from_rgba_premultiplied(size, image.data());
            let [_, _, w, h] = widget.rect;
            let targets = if widget.parts.is_empty() {
                &widget.buttons
            } else {
                &widget.parts
            };
            self.drawn = Some((image, [w, h], targets.clone()));
        }
        true
    }

    /// Asks for one render into `cards[key]`; false while the previous one is on its way.
    pub(super) fn render(
        &mut self,
        key: &str,
        profile: Value,
        commands: &mut Vec<Command>,
    ) -> bool {
        if self.waiting.iter().any(|(k, _)| k == key) {
            return false;
        }
        self.waiting.push((key.to_owned(), profile.clone()));
        commands.push(Command::Render {
            profile,
            sample: true,
        });
        true
    }

    /// An SVG the user picked for the mouse being edited.
    pub fn on_drawing(&mut self, svg: String) {
        if let Some(studio) = &mut self.studio {
            studio.node.insert("svg".into(), svg.into());
        }
    }

    /// The style files arrived: draw a card for each new or changed one.
    pub fn on_files(&mut self, files: Vec<StyleFile>, commands: &mut Vec<Command>) {
        for (name, file) in &files {
            let Ok(file) = file else { continue };
            let key = my_styles::card_key(name, file);
            if self.cards.contains_key(&key) || self.waiting.iter().any(|(k, _)| *k == key) {
                continue;
            }
            let profile = my_styles::card_profile(file);
            self.waiting.push((key, profile.clone()));
            commands.push(Command::Render {
                profile,
                sample: true,
            });
        }
        self.files = files;
    }

    fn request(&mut self, commands: &mut Vec<Command>) {
        if std::mem::replace(&mut self.requested, true) {
            return;
        }
        commands.push(Command::ListStyles);
        let hidden = Self::card_hidden_keys();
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
        for p in GamepadStyle::ALL {
            add("gamepad", &id(*p), json!({ "width": CARD_PAD_WIDTH }));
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
    pub(super) fn styles(&mut self, ui: &mut Ui, host: &HostView) {
        self.styles.request(&mut self.commands);
        // A style file may have been edited while the window was in the background.
        let focused = ui.input(|i| i.focused);
        if focused && !std::mem::replace(&mut self.styles.focused, focused) {
            self.commands.push(Command::ListStyles);
        }
        self.styles.focused = focused;
        self.styles.upload(ui);
        let Some(mut profile) = self.profile.take() else {
            page_header(ui, t("Styles"), |_| {});
            ui.label(muted(t(
                "Open or create a profile on the Profiles page first.",
            )));
            return;
        };

        let dirty = self.dirty_with(&profile);
        let (mut save, mut discard) = (false, false);
        let name = self.selected.clone().unwrap_or_default();
        page_header(ui, t("Styles"), |ui| {
            if dirty {
                save = ui.add(primary(t("Save"))).clicked();
                discard = ui.button(t("Discard")).clicked();
                ui.label(
                    muted(tr!(
                        "Unsaved changes to \"{}\" · showing on the overlay",
                        name
                    ))
                    .size(SMALL),
                );
            } else {
                ui.label(muted(tr!("Profile \"{}\"", name)).size(SMALL));
            }
        });

        let monitor = screen_view::bar(ui, &mut self.screen_edit, &mut profile, host);
        let before = screen_view::needs_view(&profile, monitor)
            .then(|| screen_view::view(&profile, monitor));
        let mut view = before.clone();
        self.styles_body(ui, view.as_mut().unwrap_or(&mut profile));
        if let (Some(before), Some(after)) = (before, view) {
            screen_view::merge(&mut profile, monitor, &before, &after);
        }
        if discard {
            profile = self.saved.clone();
        }
        self.profile = Some(profile);
        if save {
            self.save();
        }
    }

    fn styles_body(&mut self, ui: &mut Ui, profile: &mut Value) {
        if let Some(mut editor) = self.styles.studio.take() {
            let widget = if editor.node.get("widget").and_then(Value::as_str) == Some("mouse") {
                "mouse"
            } else {
                "keyboard"
            };
            let style = editor.node.get("style").cloned().unwrap_or_default();
            let look = if widget == "mouse" {
                preset_look::<MouseStyle>(style)
            } else {
                preset_look::<KeyboardStyle>(style)
            };
            let specs = self.forms.style(widget).unwrap_or_default();
            if studio::show(
                ui,
                &mut editor,
                &mut self.styles,
                profile,
                specs,
                &look,
                &mut self.commands,
            ) {
                self.styles.studio = Some(editor);
            }
            return;
        }

        let files = &self.styles.files;
        let keyboard =
            label::<KeyboardStyle>(profile, "keyboard", files, self.forms.style("keyboard"));
        let mouse = label::<MouseStyle>(profile, "mouse", files, self.forms.style("mouse"));
        let gamepad = label::<GamepadStyle>(profile, "gamepad", files, self.forms.style("gamepad"));
        let tab = |kind: &str, style: Option<String>| match style {
            Some(style) => format!("{kind} · {style}"),
            None => kind.to_owned(),
        };
        let tabs = [
            tab(t("Keyboard"), keyboard),
            tab(t("Mouse"), mouse),
            tab(t("Gamepad"), gamepad),
        ];
        segmented(
            ui,
            &mut self.styles.tab,
            &tabs.each_ref().map(String::as_str),
        );
        let widget = TABS[self.styles.tab];
        if first(&profile["layout"], widget).is_some() {
            ui.add_space(S1);
            ui.horizontal(|ui| {
                opacity(ui, profile, widget);
                if widget != "gamepad" {
                    ui.add_space(S5);
                    ui.add(toggle(&mut self.styles.pro))
                        .on_hover_text(t("Set up every key and mouse button on its own"));
                    ui.label(t("Pro mode"));
                }
            });
        }
        ui.add_space(S4);

        let (state, commands) = (&mut self.styles, &mut self.commands);
        match widget {
            "gamepad" => section::<GamepadStyle>(ui, state, profile, widget, &self.forms, commands),
            "mouse" => section::<MouseStyle>(ui, state, profile, widget, &self.forms, commands),
            _ => section::<KeyboardStyle>(ui, state, profile, widget, &self.forms, commands),
        }
    }

    fn dirty_with(&self, profile: &Value) -> bool {
        *profile != self.saved
    }
}

/// How solid every `widget` of the profile is.
fn opacity(ui: &mut Ui, profile: &mut Value, widget: &str) {
    let shared = shared_opacity(profile);
    let own = first(&profile["layout"], widget)
        .and_then(|node| node.get("opacity"))
        .and_then(Value::as_f64);
    let mut percent = (own.unwrap_or(shared) * 100.0).round() as u32;
    ui.label(t("Opacity"));
    let slider = egui::Slider::new(&mut percent, 10..=100).suffix("%");
    if ui
        .add(slider)
        .on_hover_text(t("100 % = nothing shows through"))
        .changed()
    {
        each(&mut profile["layout"], widget, &mut |node| {
            node.insert("opacity".into(), (f64::from(percent) / 100.0).into());
        });
    }
}

/// The chosen card's name, for the tab.
fn label<P: Preset>(
    profile: &Value,
    widget: &str,
    files: &[StyleFile],
    specs: Option<&[FieldSpec]>,
) -> Option<String> {
    let preset = current::<P>(profile, widget)?;
    let node = first(&profile["layout"], widget)?;
    Some(
        match my_styles::chosen::<P>(node, files, specs.unwrap_or_default()) {
            Chosen::Preset => t(preset.name()).to_owned(),
            Chosen::Mine(name) => name,
            Chosen::Custom => t("Custom").to_owned(),
        },
    )
}

/// The profile's own widget drawn large; in the keyboard's case, keys are picked by clicking them.
fn board(
    ui: &mut Ui,
    state: &mut StylesState,
    node: &Map<String, Value>,
    widget: &str,
    commands: &mut Vec<Command>,
) {
    // Drawn large and shrunk to fit, so it stays crisp.
    // At full size and solid, whatever the widget's own settings.
    let mut node = node.clone();
    node.remove("size");
    node.remove("opacity");
    let preview = json!({ "opacity": 1.0, "scale": 2.0, "layout": { "row": [node] } });
    if state.asked.as_ref() != Some(&preview) {
        state.asked = Some(preview.clone());
        commands.push(Command::Arrange(preview));
    }
    if let Some((image, size, parts)) = state.drawn.take() {
        let texture = ui
            .ctx()
            .load_texture("style-board", image, TextureOptions::LINEAR);
        state.board = Some(Board {
            texture,
            size,
            parts,
        });
    }
    let Some(board) = &state.board else {
        ui.spinner();
        return;
    };
    let width = ui.available_width();
    let k = ((width - S4) / board.size[0])
        .min(420.0 / board.size[1])
        .min(1.4);
    let height = board.size[1] * k + S4;
    let (area, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    ui.painter().rect_filled(area, R_CONTROL, STAGE);
    let at = egui::Rect::from_center_size(
        area.center(),
        egui::vec2(board.size[0] * k, board.size[1] * k),
    );
    egui::Image::new(&board.texture).paint_at(ui, at);
    let rect_of = |[x, y, w, h]: [f32; 4]| {
        egui::Rect::from_min_size(at.min + egui::vec2(x, y) * k, egui::vec2(w, h) * k)
    };
    if widget == "mouse" {
        // Later shapes sit on top: the wheel wins over the buttons around it.
        let hit = |p| {
            board
                .parts
                .iter()
                .filter(|(_, r)| rect_of(*r).contains(p))
                .min_by(|a, b| (a.1[2] * a.1[3]).total_cmp(&(b.1[2] * b.1[3])))
        };
        let number = |name: &str| -> Option<usize> {
            name.strip_prefix(t("Mouse"))?
                .parse::<usize>()
                .ok()?
                .checked_sub(1)
        };
        if let Some((_, r)) = board
            .parts
            .iter()
            .find(|(n, _)| number(n) == Some(state.button))
        {
            ui.painter().rect_stroke(
                rect_of(*r),
                3,
                egui::Stroke::new(1.5, ACCENT),
                egui::epaint::StrokeKind::Outside,
            );
        }
        if response.clicked()
            && let Some(i) = response
                .interact_pointer_pos()
                .and_then(hit)
                .and_then(|(name, _)| number(name))
        {
            state.button = i;
        }
        ui.label(muted(t("Click a button on the mouse, or pick it on the right.")).size(SMALL));
        return;
    }
    for (name, r) in &board.parts {
        if state.picked.contains(name) {
            ui.painter().rect_stroke(
                rect_of(*r),
                3,
                egui::Stroke::new(2.0, ACCENT),
                egui::epaint::StrokeKind::Outside,
            );
        }
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        let hit = board
            .parts
            .iter()
            .rev()
            .find(|(_, r)| rect_of(*r).contains(p));
        let shift = ui.input(|i| i.modifiers.shift);
        match hit {
            Some((name, _)) if shift => match state.picked.iter().position(|k| k == name) {
                Some(i) => {
                    state.picked.remove(i);
                }
                None => state.picked.push(name.clone()),
            },
            Some((name, _)) => state.picked = vec![name.clone()],
            None => state.picked.clear(),
        }
    }
    ui.add_space(S2);
    ui.label(
        muted(t(
            "Click a key; Shift-click adds more. Or take a whole group:",
        ))
        .size(SMALL),
    );
    ui.horizontal_wrapped(|ui| {
        for group in super::keys::GROUPS {
            let names: Vec<String> = board
                .parts
                .iter()
                .map(|(n, _)| n)
                .filter(|n| super::keys::group(n) == group)
                .cloned()
                .collect();
            if !names.is_empty() && ui.button(t(group)).clicked() {
                state.picked = names;
            }
        }
        if ui.button(t("All")).clicked() {
            state.picked = board.parts.iter().map(|(n, _)| n.clone()).collect();
        }
        if ui.button(t("Clear")).clicked() {
            state.picked.clear();
        }
    });
    ui.add_space(S3);
}

/// Every option of the preset named `style`, for the form's starting values.
fn preset_look<P: Preset>(style: Value) -> Value {
    let preset: P = serde_json::from_value(style).unwrap_or_default();
    serde_json::to_value(preset.look()).unwrap_or_default()
}

/// The option list with `look`'s values as the defaults.
pub(super) fn with_defaults(specs: &[FieldSpec], look: &Value) -> Vec<FieldSpec> {
    specs
        .iter()
        .map(|s| FieldSpec {
            default: look.get(&s.key).cloned(),
            ..s.clone()
        })
        .collect()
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
    state: &mut StylesState,
    profile: &mut Value,
    widget: &str,
    forms: &Forms,
    commands: &mut Vec<Command>,
) {
    let specs = forms.style(widget);
    let Some(current) = current::<P>(profile, widget) else {
        card(ui, "", |ui| {
            ui.label(muted(t(&format!(
                "This profile has no {widget}; add one on the Profiles page to style it."
            ))));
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

    let chosen = my_styles::chosen::<P>(&node, &state.files, specs.unwrap_or_default());
    let preset_chosen = chosen == Chosen::Preset;
    // The gallery and the panel both read it.
    let chosen_look = chosen.clone();
    let mut picked = None;
    let pro_mode = state.pro && widget != "gamepad";
    let node_before = node.clone();
    let picked_keys = state.picked.clone();
    let shown_button = state.button;
    let mut button = state.button;
    let mut gallery = |ui: &mut Ui| {
        ui.set_width(gallery_width);
        // Pro mode shows your own widget large in place of the cards.
        if pro_mode {
            board(ui, state, &node_before, widget, commands);
        }
        for row in P::ALL
            .chunks(columns)
            .take(if pro_mode { 0 } else { usize::MAX })
        {
            ui.columns(columns, |cols| {
                for (col, p) in cols.iter_mut().zip(row) {
                    let image = state.cards.get(&format!("{widget}/{}", id(*p)));
                    let selected = preset_chosen && *p == current;
                    if style_tile(col, selected, t(p.name()), t(p.about()), image) {
                        picked = Some(*p);
                    }
                }
            });
            ui.add_space(S3 - S2);
        }
        // Style files hold keyboards and mice only.
        if let Some(specs) = specs.filter(|_| widget != "gamepad") {
            my_styles::section(
                ui, state, profile, widget, specs, columns, commands, &chosen,
            );
        }
    };
    let before = node.clone();
    let mut side_panel = |ui: &mut Ui, node: &mut Map<String, Value>| {
        let mut table = Value::Object(std::mem::take(node));
        if pro_mode && widget == "mouse" {
            card(ui, "", |ui| {
                pro::button_form(ui, &mut table, &mut button, forms)
            });
        } else if pro_mode && let Some(first) = picked_keys.last() {
            card(ui, "", |ui| {
                let title = match picked_keys.len() {
                    1 => first.clone(),
                    n => tr!("{} keys", n),
                };
                ui.label(semibold(title, HEADING + 3.0));
                ui.add_space(S2);
                pro::key_form(ui, &mut table, first, &picked_keys, forms);
            });
        } else {
            if let Value::Object(map) = &mut table {
                inspector(ui, current, &chosen_look, specs, map);
            }
        }
        if let Value::Object(map) = table {
            *node = map;
        }
    };
    if side {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S5;
            ui.vertical(&mut gallery);
            ui.vertical(|ui| {
                ui.set_width(INSPECTOR_WIDTH);
                side_panel(ui, &mut node);
            });
        });
    } else {
        ui.vertical(&mut gallery);
        ui.add_space(S3);
        side_panel(ui, &mut node);
    }
    // A click on the picture already wrote `state.button`; otherwise the list's choice stands.
    if button != shown_button {
        state.button = button;
    }

    let Some(specs) = specs else { return };
    if let Some(p) = picked.filter(|p| *p != current || !preset_chosen) {
        // A new style starts clean: the old fine-tuning was made for another look.
        let style = id(p);
        each(&mut profile["layout"], widget, &mut |node| {
            node.insert("style".to_owned(), Value::String(style.clone()));
            // This one is a particular board: show it as that board.
            if style == "tangerine" {
                node.insert("preset".to_owned(), "compact".into());
                node.remove("hidden_keys");
                node.remove("key_offsets");
            }
            for key in specs.iter().map(|s| s.key.as_str()).chain(my_styles::DRAWN) {
                node.remove(key);
            }
        });
    } else if node != before {
        each(&mut profile["layout"], widget, &mut |other| {
            for key in specs.iter().map(|s| s.key.as_str()).chain(my_styles::DRAWN) {
                match node.get(key) {
                    Some(v) => other.insert(key.to_owned(), v.clone()),
                    None => other.remove(key),
                };
            }
        });
    }
}

/// Fine-tuning of the picked look; every option starts at the style's own value.
fn inspector<P: Preset>(
    ui: &mut Ui,
    current: P,
    chosen: &Chosen,
    specs: Option<&[FieldSpec]>,
    node: &mut Map<String, Value>,
) {
    card(ui, "", |ui| {
        ui.spacing_mut().combo_width = 140.0;
        ui.spacing_mut().slider_width = 90.0;
        let (title, about) = match chosen {
            Chosen::Preset => (t(current.name()), t(current.about()).to_owned()),
            Chosen::Mine(name) => (
                name.as_str(),
                tr!("Your style, from {}.", t(current.name())),
            ),
            Chosen::Custom => (
                t("Custom"),
                t("A look that isn't saved as a style yet.").to_owned(),
            ),
        };
        ui.label(semibold(title, HEADING + 3.0));
        ui.label(muted(about).size(SMALL));
        let Some(specs) = specs else { return };
        ui.add_space(S2);
        hairline(ui);
        ui.add_space(S3);
        let look = serde_json::to_value(current.look()).unwrap_or_default();
        let specs = with_defaults(specs, &look);
        let widget = node
            .get("widget")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        form(ui, format!("style-{widget}"), &specs, node, |_| None);
        ui.add_space(S2);
        ui.label(muted(t("↺ returns an option to the style's value.")).size(SMALL));
    });
}

/// A style card; true when clicked.
pub(super) fn style_tile(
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

pub(super) fn first<'a>(node: &'a Value, widget: &str) -> Option<&'a Map<String, Value>> {
    if node["widget"] == widget {
        return node.as_object();
    }
    tree::children(node)?.iter().find_map(|c| first(c, widget))
}

pub(super) fn each(node: &mut Value, widget: &str, f: &mut impl FnMut(&mut Map<String, Value>)) {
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
