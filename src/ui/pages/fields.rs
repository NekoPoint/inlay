//! One schema-driven option control per field; unset fields show their default.

use crate::lang::t;
use egui::{Align, Layout, RichText, Sense, Ui, vec2};
use serde_json::{Map, Value};

use super::{CONTROL_HEIGHT, ICON, MUTED, S1, S3, TEXT, gradient, icon, keys, muted, toggle};
use crate::ui::schema::{FieldKind, FieldSpec, tidy};

const LABEL_WIDTH: f32 = 168.0;
const HELP_WIDTH: f32 = 440.0;

/// One row per option: a fixed label column centered on the control's first line, the control,
/// then its help. The key picker and gradient bar take the full width under their label.
/// `fallback` gives the value an unset optional number shows (what "auto" means now).
pub fn form(
    ui: &mut Ui,
    id: impl egui::AsIdSalt,
    specs: &[FieldSpec],
    map: &mut Map<String, Value>,
    fallback: impl Fn(&str) -> Option<f64>,
) {
    ui.push_id(id, |ui| {
        ui.spacing_mut().item_spacing.y = S1;
        let label_width = label_width(ui);
        // Room for the value box after the slider, so rows never run past the edge.
        let slider_room = ui.available_width() - label_width - 2.0 * S3 - 72.0;
        ui.spacing_mut().slider_width = ui.spacing().slider_width.min(slider_room.max(60.0));
        for (i, spec) in specs.iter().enumerate() {
            if i > 0 {
                ui.add_space(S3);
            }
            ui.push_id(&spec.key, |ui| {
                if matches!(spec.kind, FieldKind::Keys | FieldKind::Gradient) {
                    label(ui, spec, map, ui.available_width());
                    help(ui, spec);
                    control(ui, spec, map, None);
                } else {
                    ui.horizontal_top(|ui| {
                        label(ui, spec, map, label_width);
                        ui.vertical(|ui| {
                            control(ui, spec, map, fallback(&spec.key));
                            help(ui, spec);
                        });
                    });
                }
            });
        }
    });
}

fn label_width(ui: &Ui) -> f32 {
    LABEL_WIDTH.min(ui.available_width() * 0.32)
}

/// A form row for a control that isn't a schema field, on the same label column.
pub fn row(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) {
    let width = label_width(ui);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(width, CONTROL_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(vec2(width, CONTROL_HEIGHT));
                ui.label(RichText::new(text).color(TEXT));
            },
        );
        ui.vertical(add);
    });
    ui.add_space(S3);
}

fn help(ui: &mut Ui, spec: &FieldSpec) {
    if let Some(help) = &spec.help {
        ui.scope(|ui| {
            ui.set_max_width(HELP_WIDTH.min(ui.available_width()));
            ui.label(muted(help.as_str()).small());
        });
    }
}

/// Option name, muted while unset, and a reset button at the column's end while it's set.
fn label(ui: &mut Ui, spec: &FieldSpec, map: &mut Map<String, Value>, width: f32) {
    let is_set = map.get(&spec.key).is_some_and(|v| !v.is_null());
    let resettable = is_set && (spec.default.is_some() || spec.optional);
    ui.allocate_ui_with_layout(
        vec2(width, CONTROL_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(width, CONTROL_HEIGHT));
            let text = RichText::new(&spec.label).color(if is_set { TEXT } else { MUTED });
            let label = ui.add(egui::Label::new(text).truncate());
            if let Some(help) = &spec.help {
                label.on_hover_text(help);
            }
            if resettable {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(S3);
                    if reset_button(ui).clicked() {
                        map.remove(&spec.key);
                    }
                });
            }
        },
    );
}

fn reset_button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    let color = if response.hovered() { TEXT } else { MUTED };
    if response.hovered() {
        ui.painter().rect_filled(rect, super::R_SMALL, super::HOVER);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon::RESET,
        egui::FontId::new(ICON - 4.0, egui::FontFamily::Name(super::ICONS.into())),
        color,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t("Back to default"))
}

fn control(ui: &mut Ui, spec: &FieldSpec, map: &mut Map<String, Value>, fallback: Option<f64>) {
    let key = spec.key.as_str();
    let current = map
        .get(key)
        .filter(|v| !v.is_null())
        .or(spec.default.as_ref())
        .cloned()
        .unwrap_or(Value::Null);
    match spec.kind {
        FieldKind::Boolean => {
            let mut on = current.as_bool().unwrap_or(false);
            if ui
                .allocate_ui_with_layout(
                    vec2(0.0, CONTROL_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| ui.add(toggle(&mut on)),
                )
                .inner
                .changed()
            {
                map.insert(key.to_owned(), on.into());
            }
        }
        FieldKind::Enum => {
            let value = current.as_str().unwrap_or_default().to_owned();
            let label = spec
                .options
                .iter()
                .find(|o| o.value == value)
                .map_or(value.clone(), |o| o.label.clone());
            super::combo(ui.scope_id().with(key))
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for option in &spec.options {
                        let r = ui.selectable_label(option.value == value, &option.label);
                        let r = match &option.help {
                            Some(help) => r.on_hover_text(help),
                            None => r,
                        };
                        if r.clicked() {
                            map.insert(key.to_owned(), option.value.clone().into());
                        }
                    }
                });
        }
        FieldKind::Color => {
            let mut rgb = rgb_of(&current);
            ui.horizontal(|ui| {
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    map.insert(key.to_owned(), rgb_value(rgb));
                }
                ui.label(muted(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])).monospace());
            });
        }
        FieldKind::Rgba => {
            // RGB and alpha get separate controls: egui's RGBA picker round-trips through
            // premultiplied HSVA, so moving its alpha shifted the color and alpha 0 lost it.
            let rgba = rgba_of(&current);
            let [r, g, b, a] = rgba;
            let mut rgb = [r, g, b];
            let mut percent = alpha_percent(a);
            ui.horizontal(|ui| {
                let hex = format!("#{r:02x}{g:02x}{b:02x}");
                if ui
                    .color_edit_button_srgb(&mut rgb)
                    .on_hover_text(hex)
                    .changed()
                {
                    map.insert(key.to_owned(), rgba_value(with_rgb(rgba, rgb)));
                }
                let slider = egui::Slider::new(&mut percent, 0..=100).suffix("%");
                if ui
                    .add(slider)
                    .on_hover_text(t(
                        "How solid this color is: 100 % hides what is behind, 0 % is invisible",
                    ))
                    .changed()
                {
                    map.insert(key.to_owned(), rgba_value(with_alpha(rgba, percent)));
                }
            });
        }
        FieldKind::Pair => {
            let mut pair = [0, 1].map(|i| current[i].as_f64().unwrap_or(0.0));
            let mut changed = false;
            ui.horizontal(|ui| {
                for v in &mut pair {
                    changed |= ui
                        .add(egui::DragValue::new(v).speed(0.5).max_decimals(2))
                        .changed();
                }
            });
            if changed {
                map.insert(key.to_owned(), Value::Array(pair.map(number).to_vec()));
            }
        }
        FieldKind::Number | FieldKind::Integer => number_control(ui, spec, map, &current, fallback),
        FieldKind::String => {
            let mut text = current.as_str().unwrap_or_default().to_owned();
            let edit = egui::TextEdit::singleline(&mut text)
                .desired_width(ui.available_width().min(240.0));
            if ui.add(edit).changed() {
                if text.is_empty() && spec.optional {
                    map.remove(key);
                } else {
                    map.insert(key.to_owned(), text.into());
                }
            }
        }
        FieldKind::Gradient => {
            let mut stops = current.as_array().cloned().unwrap_or_default();
            if gradient::editor(ui, ui.scope_id().with(key), &mut stops) {
                map.insert(key.to_owned(), Value::Array(stops));
            }
        }
        FieldKind::Keys => {
            let preset = map
                .get("preset")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned();
            let mut hidden: Vec<String> = current
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            // The keyboard picture needs more room than the options column has.
            let open_id = ui.scope_id().with("key picker");
            let mut open = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
            if ui.button(t("Choose keys…")).clicked() {
                open = true;
            }
            let mut changed = false;
            egui::Window::new(t("Keys to show"))
                .id(open_id)
                .open(&mut open)
                .collapsible(false)
                .default_width(760.0)
                .show(ui.ctx(), |ui| {
                    changed = keys::picker(ui, &preset, &mut hidden);
                });
            ui.data_mut(|d| d.insert_temp(open_id, open));
            if changed {
                if hidden.is_empty() {
                    map.remove(key);
                } else {
                    map.insert(key.to_owned(), hidden.into());
                }
            }
        }
        FieldKind::Unknown => {
            ui.label(muted(current.to_string()).monospace());
        }
    }
}

fn number_control(
    ui: &mut Ui,
    spec: &FieldSpec,
    map: &mut Map<String, Value>,
    current: &Value,
    fallback: Option<f64>,
) {
    let key = spec.key.as_str();
    let integer = spec.kind == FieldKind::Integer;
    // Tidied, so the slider's step snapping doesn't count f32 noise (0.6000000238) as an edit.
    let shown = current.as_f64().or(fallback).map(tidy);
    let Some(mut v) = shown else {
        // Optional, no default: "auto" until the user sets it.
        ui.horizontal(|ui| {
            ui.label(muted(t("auto")));
            if ui.small_button(t("Set")).clicked() {
                map.insert(key.to_owned(), number(spec.min.unwrap_or(0.0)));
            }
        });
        return;
    };
    let changed = match (spec.min, spec.max) {
        (Some(lo), Some(hi)) => {
            let mut slider = egui::Slider::new(&mut v, lo..=hi);
            if let Some(step) = spec.step {
                slider = slider.step_by(step);
            }
            if integer {
                slider = slider.integer();
            }
            ui.add(slider).changed()
        }
        (lo, hi) => {
            let speed = spec.step.unwrap_or(if integer {
                1.0
            } else {
                // Small values (e.g. 0.00002) need a small step to show their digits.
                if v == 0.0 { 0.01 } else { v.abs() * 0.01 }
            });
            let mut drag = egui::DragValue::new(&mut v).speed(speed);
            drag = drag.range(lo.unwrap_or(f64::NEG_INFINITY)..=hi.unwrap_or(f64::INFINITY));
            if integer {
                drag = drag.max_decimals(0);
            }
            ui.add(drag).changed()
        }
    };
    let v = if integer { v.round() } else { tidy(v) };
    if changed && shown != Some(v) {
        map.insert(key.to_owned(), number(v));
    }
}

/// Whole numbers as integers (like a hand-written file), others trimmed of f32 noise.
pub fn number(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::from(v as i64)
    } else {
        Value::from(tidy(v))
    }
}

pub fn rgb_of(value: &Value) -> [u8; 3] {
    [0, 1, 2].map(|i| value[i].as_f64().unwrap_or(255.0).clamp(0.0, 255.0) as u8)
}

/// `[r, g, b]` reads as opaque.
pub fn rgba_of(value: &Value) -> [u8; 4] {
    let [r, g, b] = rgb_of(value);
    let a = value[3].as_f64().unwrap_or(255.0).clamp(0.0, 255.0) as u8;
    [r, g, b, a]
}

fn alpha_percent(a: u8) -> u32 {
    (a as u32 * 100 + 127) / 255
}

fn with_alpha([r, g, b, _]: [u8; 4], percent: u32) -> [u8; 4] {
    [r, g, b, ((percent.min(100) * 255 + 50) / 100) as u8]
}

fn with_rgb([.., a]: [u8; 4], [r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, a]
}

pub fn rgba_value(rgba: [u8; 4]) -> Value {
    let n = if rgba[3] == 255 { 3 } else { 4 };
    Value::Array(rgba[..n].iter().map(|&c| Value::from(c)).collect())
}

pub fn rgb_value(rgb: [u8; 3]) -> Value {
    Value::Array(rgb.iter().map(|&c| Value::from(c)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_changes_only_alpha() {
        for percent in [0, 1, 39, 50, 100] {
            let [r, g, b, _] = with_alpha([100, 200, 50, 255], percent);
            assert_eq!([r, g, b], [100, 200, 50]);
        }
        assert_eq!(with_alpha([100, 200, 50, 255], 0)[3], 0);
        assert_eq!(with_alpha([100, 200, 50, 0], 100)[3], 255);
    }

    #[test]
    fn rgb_changes_keep_alpha() {
        assert_eq!(with_rgb([100, 200, 50, 100], [1, 2, 3]), [1, 2, 3, 100]);
        assert_eq!(with_rgb([100, 200, 50, 0], [9, 9, 9]), [9, 9, 9, 0]);
    }

    #[test]
    fn every_alpha_percent_round_trips() {
        for percent in 0..=100 {
            let a = with_alpha([0, 0, 0, 0], percent)[3];
            assert_eq!(alpha_percent(a), percent);
        }
    }

    #[test]
    fn saved_rgba_reopens_unchanged() {
        for rgba in [[100, 200, 50, 255], [100, 200, 50, 100], [100, 200, 50, 0]] {
            assert_eq!(rgba_of(&rgba_value(rgba)), rgba);
        }
        assert_eq!(
            rgba_value([100, 200, 50, 100]),
            serde_json::json!([100, 200, 50, 100])
        );
    }
}
