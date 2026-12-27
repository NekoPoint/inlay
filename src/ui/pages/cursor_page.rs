//! Cursor page: every setting of the cursor effects, next to a field that shows them under the mouse
//! with the overlay's own drawing.

use crate::lang::t;
use crate::tr;
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, vec2};

use super::{
    AppUi, MUTED, R_CARD, S2, S3, S4, SMALL, STAGE, card, muted, page_header, primary, segmented,
    toggle,
};
use crate::cursor_style::{self as style, ClickShape, CursorEffects, HaloShape, Rgb, ScrollShape};
use crate::ui::host::{Command, HostView};

const FIELD_HEIGHT: f32 = 320.0;

#[derive(Default)]
pub struct TryField {
    /// Clicks and wheel notches in the field: where, when, color, `Some(up)` for the wheel.
    marks: Vec<(Pos2, Instant, Rgb, Option<bool>)>,
    trail: Vec<(Pos2, Instant)>,
    textures: Vec<TextureHandle>,
}

impl TryField {
    /// Draws `pixmap` (physical px) with its top-left at `corner`, in the next free texture.
    fn put(
        &mut self,
        ui: &Ui,
        used: &mut usize,
        pixmap: &tiny_skia::Pixmap,
        corner: Pos2,
        clip: Rect,
    ) {
        let size = [pixmap.width() as usize, pixmap.height() as usize];
        let image = ColorImage::from_rgba_premultiplied(size, pixmap.data());
        match self.textures.get_mut(*used) {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            None => self.textures.push(ui.ctx().load_texture(
                "cursor-try",
                image,
                TextureOptions::LINEAR,
            )),
        }
        let size = vec2(size[0] as f32, size[1] as f32) / ui.ctx().pixels_per_point();
        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
        ui.painter_at(clip).image(
            self.textures[*used].id(),
            Rect::from_min_size(corner, size),
            uv,
            Color32::WHITE,
        );
        *used += 1;
    }

    fn show(&mut self, ui: &mut Ui, fx: &CursorEffects) {
        let width = ui.available_width();
        let (area, response) =
            ui.allocate_exact_size(vec2(width, FIELD_HEIGHT), Sense::click_and_drag());
        ui.painter().rect_filled(area, R_CARD, STAGE);
        let now = Instant::now();
        let scale = ui.ctx().pixels_per_point();
        let pointer = response
            .hover_pos()
            .or_else(|| response.interact_pointer_pos());
        let (pressed, held, wheel) = ui.input(|i| {
            let buttons = [
                (egui::PointerButton::Primary, fx.clicks.left),
                (egui::PointerButton::Secondary, fx.clicks.right),
                (egui::PointerButton::Middle, fx.clicks.middle),
                (egui::PointerButton::Extra1, fx.clicks.side),
                (egui::PointerButton::Extra2, fx.clicks.side),
            ];
            let pressed = buttons.iter().find(|(b, _)| i.pointer.button_pressed(*b));
            let held = buttons.iter().find(|(b, _)| i.pointer.button_down(*b));
            let wheel = i.events.iter().find_map(|e| match e {
                egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y > 0.0),
                _ => None,
            });
            (pressed.map(|b| b.1), held.map(|b| b.1), wheel)
        });
        if let Some(at) = pointer {
            if let Some(color) = pressed
                && fx.clicks.on
            {
                self.marks.push((at, now, color, None));
            }
            if wheel.is_some() && fx.scroll.on {
                self.marks.push((at, now, fx.scroll.color, wheel));
            }
            if fx.trail.on && self.trail.last().is_none_or(|(p, _)| *p != at) {
                self.trail.push((at, now));
            }
        }
        let age = |born: Instant, ms: u32| {
            now.saturating_duration_since(born).as_secs_f32()
                / Duration::from_millis(ms.into()).as_secs_f32()
        };
        self.trail.retain(|(_, born)| age(*born, fx.trail.ms) < 1.0);
        self.marks.retain(|(_, born, _, wheel)| {
            let ms = if wheel.is_some() {
                fx.scroll.ms
            } else {
                fx.clicks.ms
            };
            age(*born, ms) < 1.0
        });
        let mut used = 0;
        let points: Vec<(f32, f32, f32)> = self
            .trail
            .iter()
            .map(|(p, born)| (p.x * scale, p.y * scale, age(*born, fx.trail.ms)))
            .collect();
        if let Some((pixmap, (x, y))) = style::trail(&fx.trail, &points, scale) {
            let corner = egui::pos2(x as f32, y as f32) / scale;
            self.put(ui, &mut used, &pixmap, corner, area);
        }
        let centered = |at: Pos2, pixmap: &tiny_skia::Pixmap| {
            at - vec2(pixmap.width() as f32, pixmap.height() as f32) / (2.0 * scale)
        };
        if let Some(at) = pointer
            && let Some(pixmap) = style::cursor_mark(fx, true, held, scale)
        {
            self.put(ui, &mut used, &pixmap, centered(at, &pixmap), area);
        }
        for (at, born, color, wheel) in self.marks.clone() {
            let pixmap = match wheel {
                Some(up) => style::scroll(&fx.scroll, age(born, fx.scroll.ms), up, scale),
                None => style::click(&fx.clicks, color, age(born, fx.clicks.ms), scale),
            };
            if let Some(pixmap) = pixmap {
                self.put(ui, &mut used, &pixmap, centered(at, &pixmap), area);
            }
        }
        if !self.marks.is_empty() || !self.trail.is_empty() {
            ui.ctx().request_repaint();
        }
        if pointer.is_none() {
            ui.painter().text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                t("Try it here: move, click, hold, scroll"),
                egui::FontId::proportional(SMALL + 2.0),
                MUTED,
            );
        }
    }
}

/// A card with an on/off switch in its header; `body` shows while it is on.
fn effect(ui: &mut Ui, title: &str, note: &str, on: &mut bool, body: impl FnOnce(&mut Ui)) {
    card(ui, "", |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add(toggle(on));
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(title).strong());
                ui.label(muted(note).size(SMALL));
            });
        });
        if *on {
            ui.add_space(S3);
            ui.spacing_mut().slider_width = 160.0;
            body(ui);
        }
    });
    ui.add_space(S3);
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui(vec2(110.0, 20.0), |ui| {
            ui.set_min_width(110.0);
            ui.label(label);
        });
        add(ui);
    });
}

fn slider(
    ui: &mut Ui,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    unit: &str,
) {
    row(ui, label, |ui| {
        ui.add(egui::Slider::new(value, range).suffix(unit));
    });
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, label: &str, value: &mut T, options: &[(T, &str)]) {
    row(ui, label, |ui| {
        for (option, name) in options {
            ui.selectable_value(value, *option, *name);
        }
    });
}

fn color(ui: &mut Ui, label: &str, value: &mut Rgb) {
    row(ui, label, |ui| {
        ui.color_edit_button_srgb(value);
    });
}

fn settings(ui: &mut Ui, fx: &mut CursorEffects) {
    let c = &mut fx.clicks;
    effect(
        ui,
        t("Clicks"),
        t("A mark where a button is pressed."),
        &mut c.on,
        |ui| {
            choice(
                ui,
                t("Shape"),
                &mut c.shape,
                &[
                    (ClickShape::Ring, t("Ring")),
                    (ClickShape::Circle, t("Circle")),
                    (ClickShape::DoubleRing, t("Double ring")),
                    (ClickShape::Burst, t("Burst")),
                    (ClickShape::Square, t("Square")),
                    (ClickShape::Cross, t("Cross")),
                ],
            );
            slider(ui, t("Size"), &mut c.size, 16..=300, " px");
            slider(ui, t("Lasts"), &mut c.ms, 80..=2000, t(" ms"));
            slider(ui, t("Thickness"), &mut c.thickness, 1..=24, " px");
            slider(ui, t("Opacity"), &mut c.opacity, 10..=100, "%");
            row(ui, t("Movement"), |ui| {
                ui.selectable_value(&mut c.shrink, false, t("Spreads out"));
                ui.selectable_value(&mut c.shrink, true, t("Closes in"));
            });
            color(ui, t("Left button"), &mut c.left);
            color(ui, t("Right button"), &mut c.right);
            color(ui, t("Wheel button"), &mut c.middle);
            color(ui, t("Side buttons"), &mut c.side);
        },
    );
    let h = &mut fx.halo;
    effect(
        ui,
        t("Highlight"),
        t("A shape that follows the cursor."),
        &mut h.on,
        |ui| {
            choice(
                ui,
                t("Shape"),
                &mut h.shape,
                &[
                    (HaloShape::Circle, t("Circle")),
                    (HaloShape::Ring, t("Ring")),
                    (HaloShape::Square, t("Square")),
                    (HaloShape::Glow, t("Glow")),
                ],
            );
            slider(ui, t("Size"), &mut h.size, 10..=300, " px");
            slider(ui, t("Thickness"), &mut h.thickness, 1..=24, " px");
            slider(ui, t("Opacity"), &mut h.opacity, 10..=100, "%");
            slider(
                ui,
                t("Hide when still"),
                &mut h.idle_s,
                0..=60,
                t(" s (0 = never)"),
            );
            color(ui, t("Color"), &mut h.color);
        },
    );
    let trail = &mut fx.trail;
    effect(
        ui,
        t("Trail"),
        t("A fading line behind the moving cursor."),
        &mut trail.on,
        |ui| {
            slider(ui, t("Length"), &mut trail.ms, 50..=1500, t(" ms"));
            slider(ui, t("Width"), &mut trail.width, 1..=40, " px");
            slider(ui, t("Opacity"), &mut trail.opacity, 10..=100, "%");
            color(ui, t("Color"), &mut trail.color);
        },
    );
    let held = &mut fx.held;
    effect(
        ui,
        t("Held button"),
        t("Stays on the cursor while you hold or drag, in that button's click color."),
        &mut held.on,
        |ui| {
            slider(ui, t("Size"), &mut held.size, 8..=200, " px");
            slider(ui, t("Opacity"), &mut held.opacity, 10..=100, "%");
        },
    );
    let s = &mut fx.scroll;
    effect(
        ui,
        t("Scrolling"),
        t("An arrow when the wheel turns."),
        &mut s.on,
        |ui| {
            choice(
                ui,
                t("Shape"),
                &mut s.shape,
                &[
                    (ScrollShape::Chevron, t("Arrow")),
                    (ScrollShape::DoubleChevron, t("Double arrow")),
                    (ScrollShape::Triangle, t("Triangle")),
                ],
            );
            slider(ui, t("Size"), &mut s.size, 20..=300, " px");
            slider(ui, t("Lasts"), &mut s.ms, 80..=2000, t(" ms"));
            color(ui, t("Color"), &mut s.color);
        },
    );
}

impl AppUi {
    pub(super) fn cursor_page(&mut self, ui: &mut Ui, host: &HostView) {
        let Some(mut profile) = self.profile.take() else {
            page_header(ui, t("Cursor"), |_| {});
            ui.label(muted(t(
                "Open or create a profile on the Profiles page first.",
            )));
            return;
        };
        let dirty = profile != self.saved;
        let (mut save, mut discard) = (false, false);
        let name = self.selected.clone().unwrap_or_default();
        page_header(ui, t("Cursor"), |ui| {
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
        // A profile without effects of its own shows the app-wide ones.
        let current: CursorEffects = profile
            .get("cursor")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(host.cursor);
        let mut fx = current;
        let presets = CursorEffects::presets();
        let names: Vec<&str> = presets.iter().map(|(n, _)| t(n)).collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Start from"));
            let mut picked = presets
                .iter()
                .position(|(_, p)| *p == fx)
                .unwrap_or(usize::MAX);
            if segmented(ui, &mut picked, &names)
                && let Some((_, preset)) = presets.get(picked)
            {
                fx = *preset;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t("My presets"));
            for (name, saved) in &host.cursor_presets {
                if ui.selectable_label(*saved == fx, name).clicked() {
                    fx = *saved;
                    self.cursor_name.clone_from(name);
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.cursor_name)
                    .hint_text(t("Name"))
                    .char_limit(64)
                    .desired_width(160.0),
            );
            let name = self.cursor_name.trim().to_owned();
            let exists = host.cursor_presets.contains_key(&name);
            let label = if exists {
                t("Replace")
            } else {
                t("Save preset")
            };
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new(label))
                .clicked()
            {
                self.commands.push(Command::StoreCursorPreset {
                    name: name.clone(),
                    effects: Some(fx),
                });
            }
            if exists && ui.button(t("Delete")).clicked() {
                self.commands.push(Command::StoreCursorPreset {
                    name,
                    effects: None,
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(t("Shown on your screen and in screen capture.")).size(SMALL));
            if ui.button(t("Set up OBS")).clicked() {
                self.open_obs_setup(host);
            }
        });
        ui.add_space(S4);
        let width = ui.available_width();
        if width >= 860.0 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width * 0.56 - S4);
                    settings(ui, &mut fx);
                });
                ui.add_space(S4);
                ui.vertical(|ui| {
                    ui.set_width(width * 0.44);
                    // The field stays in view while the settings scroll.
                    ui.add_space((ui.clip_rect().top() - ui.cursor().top()).max(0.0));
                    self.cursor_try.show(ui, &fx);
                });
            });
        } else {
            self.cursor_try.show(ui, &fx);
            ui.add_space(S2);
            settings(ui, &mut fx);
        }
        if fx != current {
            profile["cursor"] = serde_json::json!(fx);
        }
        if discard {
            profile = self.saved.clone();
        }
        self.profile = Some(profile);
        if save {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, host, run};
    use super::super::{AppUi, Page};
    use super::*;

    #[test]
    fn a_profile_keeps_its_cursor_through_a_save() {
        let fx = CursorEffects::presets()[1].1;
        let tree = serde_json::json!({ "layout": { "row": [] }, "cursor": fx });
        let text = crate::ui::host::json_to_toml("a", &tree).unwrap();
        let profile = crate::profile::Profile::parse(&text).unwrap();
        assert_eq!(profile.cursor, Some(fx));
    }

    #[test]
    fn a_click_in_the_field_shows_the_effect() {
        let mut host = host(&["default"]);
        host.cursor = CursorEffects::presets()[0].1;
        let ctx = context();
        let mut state = AppUi::new();
        state.page = Page::Cursor;
        let profile = serde_json::json!({ "layout": { "row": [] } });
        (state.started, state.saved) = (true, profile.clone());
        state.profile = Some(profile.clone());
        let size = (1280.0, 900.0);
        let frame = |state: &mut AppUi, events| {
            run(&ctx, state, &host, events, size).textures_delta.clear();
        };
        frame(&mut state, Vec::new());
        // Scan down the right column until the field takes a press.
        for y in (200..700).step_by(40) {
            let pos = egui::pos2(1000.0, y as f32);
            for events in [
                vec![egui::Event::PointerMoved(pos)],
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
            ] {
                frame(&mut state, events);
            }
            if !state.cursor_try.marks.is_empty() {
                break;
            }
        }
        assert_eq!(state.cursor_try.marks[0].2, host.cursor.clicks.left);
        assert!(!state.cursor_try.textures.is_empty(), "drawn");
        assert_eq!(state.profile, Some(profile), "trying changes no setting");
    }
}
