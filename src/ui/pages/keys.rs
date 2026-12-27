//! Clickable keyboard for `hidden_keys`.

use crate::lang::t;
use crate::tr;
use std::sync::OnceLock;

use egui::epaint::StrokeKind;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::{ACCENT, GREEN, MUTED, PANEL_2, TEXT, muted};
use crate::widgets::keyboard::{KeyLayout, Preset, layout_info};

fn layout(preset: Preset) -> &'static KeyLayout {
    static LAYOUTS: OnceLock<[KeyLayout; 3]> = OnceLock::new();
    let [default, full, compact] =
        LAYOUTS.get_or_init(|| [Preset::Default, Preset::Full, Preset::Compact].map(layout_info));
    match preset {
        Preset::Default => default,
        Preset::Full => full,
        Preset::Compact => compact,
    }
}

pub(super) const GROUPS: [&str; 7] = [
    "Letters",
    "Numbers",
    "Function",
    "Modifiers",
    "Navigation",
    "Numpad",
    "Symbols",
];

/// The `GROUPS` entry a key name belongs to.
pub(super) fn group(name: &str) -> &'static str {
    let is_f_key = name
        .strip_prefix('F')
        .is_some_and(|n| n.parse::<u8>().is_ok());
    if name.starts_with("Key") {
        "Letters"
    } else if name.starts_with("Digit") {
        "Numbers"
    } else if is_f_key || name == "Escape" {
        "Function"
    } else if name.starts_with("Numpad") || name == "NumLock" {
        "Numpad"
    } else if ["Shift", "Control", "Alt", "Meta"]
        .iter()
        .any(|m| name.starts_with(m))
        || ["CapsLock", "Tab", "Space", "Enter", "Backspace"].contains(&name)
    {
        "Modifiers"
    } else if name.starts_with("Arrow")
        || [
            "Insert",
            "Delete",
            "Home",
            "End",
            "PageUp",
            "PageDown",
            "PrintScreen",
            "ScrollLock",
            "Pause",
        ]
        .contains(&name)
    {
        "Navigation"
    } else {
        "Symbols"
    }
}

/// Toggles names in `hidden` (which may also hold keys of the other preset); true when changed.
pub fn picker(ui: &mut Ui, preset: &str, hidden: &mut Vec<String>) -> bool {
    let preset: Preset = serde_json::from_value(preset.into()).unwrap_or_default();
    let layout = layout(preset);
    let before = hidden.clone();
    let is_hidden = |hidden: &[String], name: &str| hidden.iter().any(|h| h == name);
    let shown = layout
        .keys
        .iter()
        .filter(|k| !is_hidden(hidden, &k.name))
        .count();

    ui.horizontal_wrapped(|ui| {
        ui.label(muted(tr!(
            "Click keys to hide or show them. {} of {} shown.",
            shown,
            layout.keys.len()
        )));
        if ui
            .add_enabled(!hidden.is_empty(), egui::Button::new(t("Show all")))
            .clicked()
        {
            hidden.clear();
        }
        if ui.button(t("Hide all")).clicked() {
            for key in &layout.keys {
                if !is_hidden(hidden, &key.name) {
                    hidden.push(key.name.clone());
                }
            }
        }
    });

    ui.horizontal_wrapped(|ui| {
        for name in GROUPS {
            let keys: Vec<&str> = layout
                .keys
                .iter()
                .map(|k| k.name.as_str())
                .filter(|k| group(k) == name)
                .collect();
            if keys.is_empty() {
                continue;
            }
            let on = keys.iter().filter(|k| !is_hidden(hidden, k)).count();
            let all = on == keys.len();
            let title = t(name);
            let text = format!("{title}  {on}/{}", keys.len());
            let hint = if all {
                t("Hide this group")
            } else {
                t("Show this group")
            };
            if ui.selectable_label(all, text).on_hover_text(hint).clicked() {
                if all {
                    hidden.extend(keys.iter().map(|k| (*k).to_owned()));
                } else {
                    hidden.retain(|h| !keys.contains(&h.as_str()));
                }
            }
        }
    });

    let width = ui.available_width().min(760.0);
    let k = width / layout.size[0];
    let (board, _) = ui.allocate_exact_size(vec2(width, layout.size[1] * k), Sense::hover());
    let painter = ui.painter_at(board);
    let font = FontId::proportional((13.0 * k).clamp(9.0, 14.0));
    for key in &layout.keys {
        let [x, y, w, h] = key.rect;
        let rect =
            Rect::from_min_size(board.min + vec2(x * k, y * k), vec2(w * k, h * k)).shrink(1.5);
        let response = ui.interact(rect, ui.scope_id().with(("key", &key.name)), Sense::click());
        let off = is_hidden(hidden, &key.name);
        let (fill, stroke, text) = if off {
            (
                Color32::TRANSPARENT,
                Stroke::new(1.0, MUTED.gamma_multiply(0.5)),
                MUTED.gamma_multiply(0.6),
            )
        } else {
            (PANEL_2, Stroke::new(1.0, GREEN), TEXT)
        };
        let stroke = if response.hovered() {
            Stroke::new(1.5, ACCENT)
        } else {
            stroke
        };
        painter.rect_filled(rect, 4, fill);
        painter.rect_stroke(rect, 4, stroke, StrokeKind::Inside);
        painter.text(
            pos2(rect.center().x, rect.center().y),
            Align2::CENTER_CENTER,
            &key.label,
            font.clone(),
            text,
        );
        let state = if off {
            tr!("{}: hidden — click to show", key.name)
        } else {
            tr!("{}: shown — click to hide", key.name)
        };
        if response.on_hover_text(state).clicked() {
            if off {
                hidden.retain(|h| h != &key.name);
            } else {
                hidden.push(key.name.clone());
            }
        }
    }
    *hidden != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_keyboard_groups() {
        let count = |g| {
            layout(Preset::Full)
                .keys
                .iter()
                .filter(|k| group(&k.name) == g)
                .count()
        };
        assert_eq!(count("Letters"), 26);
        assert_eq!(count("Numbers"), 10);
        assert_eq!(count("Function"), 13);
        assert_eq!(count("Numpad"), 17);
        assert_eq!(count("Navigation"), 13);
        assert_eq!(count("Modifiers"), 11);
        assert_eq!(count("Symbols"), 11);
    }
}
