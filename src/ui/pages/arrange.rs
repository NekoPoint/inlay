//! Arrange mode of the Profiles page: drag widgets, single keys or key groups on a canvas drawn
//! by the overlay's own renderer. Positions are saved in the profile in logical px (`at` on a
//! widget, `key_offsets` on the keyboard), so monitor size and Windows scaling don't change them.

use std::time::{Duration, Instant};

use egui::epaint::StrokeKind;
use egui::{
    Color32, ColorImage, CursorIcon, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use serde_json::{Value, json};

use super::{
    ACCENT, BORDER, BORDER_STRONG, DANGER, FAINT, HEADING, MUTED, R_CARD, S1, S2, S3, SMALL, STAGE,
    TEXT, card, icon, icon_button, keys, muted, segmented, semibold, toggle, tool_button,
};
use crate::scene::Placement;
use crate::ui::host::{Command, Outcome, Reply};
use crate::ui::schema::humanize;
use crate::ui::tree;

const GRID: f32 = 8.0;
/// Keys move in finer steps than widgets.
const KEY_STEP: f32 = 4.0;
/// Screen px within which an edge snaps to a guide.
const GUIDE_REACH: f32 = 6.0;
const RENDER_DEBOUNCE: Duration = Duration::from_millis(60);
const UNDO_LIMIT: usize = 100;
const INSPECTOR_WIDTH: f32 = 230.0;
const CANVAS_MAX_HEIGHT: f32 = 520.0;
const PAD: f32 = 24.0;

/// x, y, width, height in logical px.
type Box4 = [f32; 4];

pub struct ArrangeState {
    pub open: bool,
    grid: bool,
    snap: bool,
    texture: Option<TextureHandle>,
    pending: Option<(ColorImage, Vec<Placement>)>,
    placements: Vec<Placement>,
    image_size: Vec2,
    seen: Option<Value>,
    tried: Option<Value>,
    changed_at: Instant,
    error: Option<String>,
    pub(super) selected: Option<usize>,
    /// Editing the keys of the selected keyboard.
    pub(super) keys: bool,
    groups: bool,
    key: Option<String>,
    drag: Option<Drag>,
    /// Layout trees before each change.
    undo: Vec<Value>,
    redo: Vec<Value>,
}

impl Default for ArrangeState {
    fn default() -> Self {
        Self {
            open: false,
            grid: true,
            snap: true,
            texture: None,
            pending: None,
            placements: Vec::new(),
            image_size: Vec2::ZERO,
            seen: None,
            tried: None,
            changed_at: Instant::now(),
            error: None,
            selected: None,
            keys: false,
            groups: false,
            key: None,
            drag: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

struct Drag {
    target: Target,
    /// Pointer travel and the snapped move, logical px.
    raw: Vec2,
    delta: Vec2,
    guides: Vec<Guide>,
    /// Written to the profile; drawn moved until the next render arrives.
    released: bool,
    sent: bool,
}

#[derive(Clone)]
enum Target {
    Widget(usize),
    Keys(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Guide {
    X(f32),
    Y(f32),
}

impl ArrangeState {
    /// For another profile: keeps the mode and the toggles.
    pub fn reset(&mut self) {
        *self = Self {
            open: self.open,
            grid: self.grid,
            snap: self.snap,
            ..Self::default()
        };
    }

    pub fn on_result(&mut self, outcome: Outcome) {
        match outcome {
            Ok(Reply::Arranged { image, placements }) => {
                let size = [image.width() as usize, image.height() as usize];
                let image = ColorImage::from_rgba_premultiplied(size, image.data());
                self.pending = Some((image, placements));
                self.error = None;
            }
            Ok(_) => {}
            Err(e) => {
                self.error = Some(e);
                self.drag = None;
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, profile: &mut Value) -> Option<Command> {
        if let Some((image, placements)) = self.pending.take() {
            self.image_size = vec2(image.size[0] as f32, image.size[1] as f32);
            match &mut self.texture {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => {
                    let texture = ui
                        .ctx()
                        .load_texture("arrange", image, TextureOptions::LINEAR);
                    self.texture = Some(texture);
                }
            }
            self.placements = placements;
            if self.drag.as_ref().is_some_and(|d| d.sent) {
                self.drag = None;
            }
            if self.selected.is_some_and(|i| i >= self.placements.len()) {
                self.selected = None;
                self.keys = false;
            }
        }
        let command = self.request(ui, profile);
        card(ui, "", |ui| {
            self.toolbar(ui, profile);
            ui.add_space(S3);
            if ui.available_width() >= 620.0 {
                ui.horizontal_top(|ui| {
                    let width = ui.available_width() - INSPECTOR_WIDTH - S3;
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.canvas(ui, profile);
                    });
                    ui.add_space(S3);
                    ui.vertical(|ui| {
                        ui.set_width(INSPECTOR_WIDTH);
                        self.inspector(ui, profile);
                    });
                });
            } else {
                self.canvas(ui, profile);
                ui.add_space(S3);
                self.inspector(ui, profile);
            }
        });
        self.shortcuts(ui, profile);
        command
    }

    /// Renders the profile when it changed, after a short pause.
    fn request(&mut self, ui: &Ui, profile: &Value) -> Option<Command> {
        let mut json = profile.clone();
        if let Some(map) = json.as_object_mut() {
            // Placement on screen and opacity don't change the arrangement.
            for key in ["anchor", "offset", "opacity", "highlight_opacity"] {
                map.remove(key);
            }
        }
        if json
            .get("layout")
            .is_none_or(|l| tree::widget_count(l) == 0)
        {
            return None;
        }
        if self.seen.as_ref() != Some(&json) {
            self.seen = Some(json.clone());
            self.changed_at = Instant::now();
        }
        if self.tried.as_ref() == Some(&json) {
            return None;
        }
        let waited = self.changed_at.elapsed();
        if self.tried.is_some() && waited < RENDER_DEBOUNCE {
            ui.ctx().request_repaint_after(RENDER_DEBOUNCE - waited);
            return None;
        }
        self.tried = Some(json.clone());
        if let Some(drag) = self.drag.as_mut().filter(|d| d.released) {
            drag.sent = true;
        }
        Some(Command::Arrange(json))
    }

    fn toolbar(&mut self, ui: &mut Ui, profile: &mut Value) {
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            let undo = ui
                .add_enabled(!self.undo.is_empty(), tool_button(icon::UNDO, TEXT))
                .on_hover_text("Undo (Ctrl+Z)");
            if undo.clicked() {
                self.step(profile, true);
            }
            let redo = ui
                .add_enabled(!self.redo.is_empty(), tool_button(icon::REDO, TEXT))
                .on_hover_text("Redo (Ctrl+Y)");
            if redo.clicked() {
                self.step(profile, false);
            }
            ui.add_space(S3);
            ui.add(toggle(&mut self.grid));
            ui.label("Grid");
            ui.add_space(S2);
            ui.add(toggle(&mut self.snap))
                .on_hover_text("Snap to the grid and to other items' edges and centers");
            ui.label("Snap");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let layout = &profile["layout"];
                let reset = ui
                    .add_enabled(
                        has_positions(layout),
                        icon_button(icon::RESET, "Reset layout"),
                    )
                    .on_hover_text(
                        "Back to the automatic rows and columns, every key in its place",
                    );
                if reset.clicked() {
                    self.record(profile);
                    clear_positions(&mut profile["layout"]);
                }
            });
        });
    }

    fn canvas(&mut self, ui: &mut Ui, profile: &mut Value) {
        if let Some(error) = &self.error {
            ui.label(RichText::new(format!("● {error}")).color(DANGER));
            ui.add_space(S1);
        }
        let size = bounds(&self.placements);
        let Some(texture) = self
            .texture
            .clone()
            .filter(|_| size.x > 0.0 && size.y > 0.0)
        else {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
            ui.painter().rect_filled(rect, R_CARD, STAGE);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Rendering…",
                egui::FontId::proportional(SMALL),
                MUTED,
            );
            return;
        };

        let width = ui.available_width();
        let mut k = ((width - 2.0 * PAD) / size.x).min(1.5);
        let mut height = size.y * k + 2.0 * PAD;
        if height > CANVAS_MAX_HEIGHT {
            k = (CANVAS_MAX_HEIGHT - 2.0 * PAD) / size.y;
            height = CANVAS_MAX_HEIGHT;
        }
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, height.max(160.0)), Sense::click_and_drag());
        let origin = rect.center() - size * k / 2.0;
        let screen =
            |r: Box4| Rect::from_min_size(origin + vec2(r[0], r[1]) * k, vec2(r[2], r[3]) * k);
        let logical = |p: Pos2| (p - origin) / k;

        // Pointer.
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin()).map(logical)
        {
            let target = if self.keys {
                self.key_at(p).map(|name| {
                    self.key = Some(name.clone());
                    Target::Keys(self.moving_keys(&name))
                })
            } else {
                self.widget_at(p).map(|i| {
                    self.selected = Some(i);
                    Target::Widget(i)
                })
            };
            if let Some(target) = target {
                self.drag = Some(Drag {
                    target,
                    raw: Vec2::ZERO,
                    delta: Vec2::ZERO,
                    guides: Vec::new(),
                    released: false,
                    sent: false,
                });
            }
        }
        if response.dragged()
            && let Some(drag) = self.drag.as_mut().filter(|d| !d.released)
        {
            drag.raw += response.drag_delta() / k;
            let (raw, target) = (drag.raw, drag.target.clone());
            let (delta, guides) = self.snapped(&target, raw, k);
            if let Some(drag) = &mut self.drag {
                drag.delta = delta;
                drag.guides = guides;
            }
        }
        if response.drag_stopped() {
            self.drop(profile);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos().map(logical)
        {
            if self.keys {
                self.key = self.key_at(p);
            } else {
                self.selected = self.widget_at(p);
            }
        }
        if response.double_clicked()
            && !self.keys
            && self
                .selected
                .is_some_and(|i| !self.placements[i].parts.is_empty())
        {
            self.keys = true;
            self.key = None;
        }
        let hover = response.hover_pos().map(logical);
        let over_item = hover.is_some_and(|p| {
            if self.keys {
                self.key_at(p).is_some()
            } else {
                self.widget_at(p).is_some()
            }
        });
        if self.drag.as_ref().is_some_and(|d| !d.released) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if over_item {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }

        // Paint.
        let painter = ui.painter_at(rect);
        painter.rect(
            rect,
            R_CARD,
            STAGE,
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        if self.grid {
            let step = GRID * k * if GRID * k < 6.0 { 2.0 } else { 1.0 };
            let first = origin
                - vec2(
                    ((origin.x - rect.left()) / step).floor() * step,
                    ((origin.y - rect.top()) / step).floor() * step,
                );
            let dot = FAINT.gamma_multiply(0.45);
            let mut y = first.y;
            while y < rect.bottom() {
                let mut x = first.x;
                while x < rect.right() {
                    painter.rect_filled(Rect::from_center_size(pos2(x, y), vec2(1.0, 1.0)), 0, dot);
                    x += step;
                }
                y += step;
            }
        }
        let px = self.image_size.x / size.x;
        let uv = |r: Box4| {
            Rect::from_min_max(
                pos2(r[0] * px / self.image_size.x, r[1] * px / self.image_size.y),
                pos2(
                    (r[0] + r[2]) * px / self.image_size.x,
                    (r[1] + r[3]) * px / self.image_size.y,
                ),
            )
        };
        let (moved_widget, moved_keys, delta) = match &self.drag {
            Some(Drag {
                target: Target::Widget(i),
                delta,
                ..
            }) => (Some(*i), &[][..], *delta),
            Some(Drag {
                target: Target::Keys(names),
                delta,
                ..
            }) => (None, names.as_slice(), *delta),
            None => (None, &[][..], Vec2::ZERO),
        };
        for (i, w) in self.placements.iter().enumerate() {
            let shift = if moved_widget == Some(i) {
                delta * k
            } else {
                Vec2::ZERO
            };
            let dim = self.keys && self.selected != Some(i);
            let tint = if dim {
                Color32::from_white_alpha(70)
            } else {
                Color32::WHITE
            };
            painter.image(
                texture.id(),
                screen(w.rect).translate(shift),
                uv(w.rect),
                tint,
            );
        }
        let keyboard = self
            .selected
            .filter(|_| self.keys)
            .map(|i| &self.placements[i]);
        if let Some(w) = keyboard {
            let moved: Vec<Box4> = w
                .parts
                .iter()
                .filter(|(n, _)| moved_keys.contains(n))
                .map(|(_, r)| inside(*r, w.rect))
                .collect();
            for r in &moved {
                painter.rect_filled(screen(*r), 0, STAGE);
            }
            for r in &moved {
                painter.image(
                    texture.id(),
                    screen(*r).translate(delta * k),
                    uv(*r),
                    Color32::WHITE,
                );
            }
            painter.rect_stroke(
                screen(w.rect),
                2,
                Stroke::new(1.0, BORDER_STRONG),
                StrokeKind::Outside,
            );
            let marked = |name: &String| {
                moved_keys.contains(name)
                    || (moved_keys.is_empty() && self.selected_keys().contains(name))
            };
            for (name, r) in &w.parts {
                let at = screen(inside(*r, w.rect));
                if marked(name) {
                    let at = at.translate(if moved_keys.contains(name) {
                        delta * k
                    } else {
                        Vec2::ZERO
                    });
                    painter.rect_stroke(at, 3, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
                } else if hover.is_some_and(|p| contains(inside(*r, w.rect), p))
                    && self.drag.is_none()
                {
                    painter.rect_stroke(at, 3, Stroke::new(1.0, MUTED), StrokeKind::Outside);
                }
            }
        } else {
            for (i, w) in self.placements.iter().enumerate() {
                let shift = if moved_widget == Some(i) {
                    delta * k
                } else {
                    Vec2::ZERO
                };
                let at = screen(w.rect).translate(shift);
                if self.selected == Some(i) {
                    painter.rect_stroke(at, 3, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
                } else if self.drag.is_none() && hover.is_some_and(|p| contains(w.rect, p)) {
                    painter.rect_stroke(at, 3, Stroke::new(1.0, MUTED), StrokeKind::Outside);
                }
            }
        }
        for guide in self
            .drag
            .iter()
            .filter(|d| !d.released)
            .flat_map(|d| &d.guides)
        {
            let stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.8));
            match *guide {
                Guide::X(x) => painter.vline(origin.x + x * k, rect.y_range(), stroke),
                Guide::Y(y) => painter.hline(rect.x_range(), origin.y + y * k, stroke),
            };
        }

        ui.add_space(S1);
        ui.label(
            muted(if self.keys {
                "Drag a key, or switch to Group to move its whole group. Esc goes back to widgets."
            } else {
                "Drag to move. Double-click the keyboard to move its keys. Arrows nudge 1 px, with Shift 8 px."
            })
            .size(SMALL),
        );
    }

    fn inspector(&mut self, ui: &mut Ui, profile: &mut Value) {
        let Some(i) = self.selected.filter(|i| *i < self.placements.len()) else {
            ui.label(muted("Click an item to select it."));
            return;
        };
        let paths = widget_paths(&profile["layout"]);
        let Some(path) = paths.get(i).cloned() else {
            return;
        };
        let node = tree::get(&profile["layout"], &path)
            .cloned()
            .unwrap_or(Value::Null);
        let name = humanize(node["widget"].as_str().unwrap_or_default());
        if self.keys {
            self.key_inspector(ui, profile, &path, &name);
            return;
        }
        ui.label(semibold(&name, HEADING));
        let rect = self.placements[i].rect;
        ui.label(muted(format!("{} × {} px", rect[2].round(), rect[3].round())).size(SMALL));
        ui.add_space(S2);
        let mut at = pair(&node["at"]).unwrap_or([rect[0], rect[1]]);
        let (mut changed, mut start) = (false, false);
        ui.horizontal(|ui| {
            for (label, value) in ["X", "Y"].into_iter().zip(at.iter_mut()) {
                ui.label(muted(label));
                let response = ui.add(
                    egui::DragValue::new(value)
                        .speed(1.0)
                        .range(-4000.0..=4000.0),
                );
                changed |= response.changed();
                start |= response.drag_started() || (response.changed() && !response.dragged());
            }
        });
        if start {
            self.record(profile);
        }
        if changed {
            let mut rects = self.current_rects(&profile["layout"]);
            if let Some(r) = rects.get_mut(i) {
                r[0] = at[0];
                r[1] = at[1];
            }
            pin(&mut profile["layout"], &rects);
        }
        if !self.placements[i].parts.is_empty() {
            ui.add_space(S2);
            if ui.add(icon_button(icon::KEYBOARD, "Move keys")).clicked() {
                self.keys = true;
                self.key = None;
            }
        }
    }

    fn key_inspector(&mut self, ui: &mut Ui, profile: &mut Value, path: &[usize], name: &str) {
        ui.label(semibold(format!("{name} keys"), HEADING));
        ui.add_space(S2);
        let mut mode = self.groups as usize;
        if segmented(ui, &mut mode, &["Key", "Group"]) {
            self.groups = mode == 1;
        }
        ui.add_space(S2);
        let offsets = tree::get(&profile["layout"], path)
            .and_then(|n| n.get("key_offsets"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(key) = self.key.clone() {
            let selected = self.selected_keys();
            let title = if self.groups {
                format!("{} · {} keys", keys::group(&key), selected.len())
            } else {
                key.clone()
            };
            ui.label(RichText::new(title).color(TEXT));
            let moved =
                pair(&offsets.get(&key).cloned().unwrap_or(Value::Null)).unwrap_or([0.0, 0.0]);
            ui.label(muted(format!("Moved {} , {} px", moved[0], moved[1])).size(SMALL));
            ui.add_space(S2);
            let any = selected.iter().any(|k| offsets.contains_key(k));
            let label = if self.groups {
                "Reset group"
            } else {
                "Reset key"
            };
            if ui
                .add_enabled(any, icon_button(icon::RESET, label))
                .clicked()
            {
                self.record(profile);
                set_key_offsets(&mut profile["layout"], path, &selected, None);
            }
        } else {
            ui.label(muted("Click a key to select it."));
        }
        ui.add_space(S2);
        if ui
            .add_enabled(
                !offsets.is_empty(),
                icon_button(icon::RESET, "Reset all keys"),
            )
            .clicked()
        {
            self.record(profile);
            let all: Vec<String> = offsets.keys().cloned().collect();
            set_key_offsets(&mut profile["layout"], path, &all, None);
        }
        ui.add_space(S2);
        if ui.button("Done").clicked() {
            self.keys = false;
            self.key = None;
        }
    }

    fn shortcuts(&mut self, ui: &Ui, profile: &mut Value) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (redo, undo) = ui.input_mut(|i| {
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y);
            (redo, i.consume_key(Modifiers::COMMAND, Key::Z))
        });
        if undo {
            self.step(profile, true);
        }
        if redo {
            self.step(profile, false);
        }
        if self.keys && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.keys = false;
            self.key = None;
        }
        let nudge = ui.input_mut(|i| {
            let step = if i.modifiers.shift { GRID } else { 1.0 };
            let mut v = Vec2::ZERO;
            for (key, d) in [
                (Key::ArrowLeft, vec2(-step, 0.0)),
                (Key::ArrowRight, vec2(step, 0.0)),
                (Key::ArrowUp, vec2(0.0, -step)),
                (Key::ArrowDown, vec2(0.0, step)),
            ] {
                if i.consume_key(Modifiers::NONE, key) || i.consume_key(Modifiers::SHIFT, key) {
                    v += d;
                }
            }
            v
        });
        if nudge == Vec2::ZERO || self.drag.is_some() {
            return;
        }
        let Some(i) = self.selected else {
            return;
        };
        if self.keys {
            if self.key.is_some() {
                let path = widget_paths(&profile["layout"]).get(i).cloned();
                let names = self.selected_keys();
                if let Some(path) = path {
                    self.record(profile);
                    set_key_offsets(&mut profile["layout"], &path, &names, Some(nudge));
                }
            }
        } else {
            self.record(profile);
            let mut rects = self.current_rects(&profile["layout"]);
            if let Some(r) = rects.get_mut(i) {
                r[0] += nudge.x;
                r[1] += nudge.y;
            }
            pin(&mut profile["layout"], &rects);
        }
    }

    /// Snapped move for `raw` pointer travel, and the guides it lines up with.
    fn snapped(&self, target: &Target, raw: Vec2, k: f32) -> (Vec2, Vec<Guide>) {
        let (moving, others) = self.split(target);
        let Some(moving) = union(&moving) else {
            return (raw, Vec::new());
        };
        let mut delta = [raw.x, raw.y];
        let mut guides = Vec::new();
        if self.snap {
            let reach = GUIDE_REACH / k;
            for axis in 0..2 {
                let lines = |r: Box4| [r[axis], r[axis] + r[axis + 2] / 2.0, r[axis] + r[axis + 2]];
                let mine = lines(moving).map(|l| l + delta[axis]);
                let best = others
                    .iter()
                    .flat_map(|o| lines(*o))
                    .flat_map(|line| mine.iter().map(move |m| (line - m, line)))
                    .filter(|(d, _)| d.abs() <= reach)
                    .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
                if let Some((d, line)) = best {
                    delta[axis] += d;
                    guides.push(if axis == 0 {
                        Guide::X(line)
                    } else {
                        Guide::Y(line)
                    });
                } else if matches!(target, Target::Widget(_)) {
                    delta[axis] =
                        ((moving[axis] + delta[axis]) / GRID).round() * GRID - moving[axis];
                } else {
                    delta[axis] = (delta[axis] / KEY_STEP).round() * KEY_STEP;
                }
            }
        }
        if let (Target::Keys(_), Some(w)) = (target, self.selected.map(|i| &self.placements[i])) {
            // Keys stay inside their keyboard's top-left corner.
            let (left, top) = self
                .split(target)
                .0
                .iter()
                .fold((f32::MAX, f32::MAX), |(l, t), r| {
                    (l.min(r[0] - w.rect[0]), t.min(r[1] - w.rect[1]))
                });
            delta[0] = delta[0].max(-left);
            delta[1] = delta[1].max(-top);
        }
        (vec2(delta[0], delta[1]), guides)
    }

    /// Rects that move with `target`, and the ones to line up with, from the overlay's top-left.
    fn split(&self, target: &Target) -> (Vec<Box4>, Vec<Box4>) {
        match target {
            Target::Widget(i) => {
                let (mut moving, mut others) = (Vec::new(), Vec::new());
                for (j, w) in self.placements.iter().enumerate() {
                    if j == *i {
                        moving.push(w.rect)
                    } else {
                        others.push(w.rect)
                    }
                }
                (moving, others)
            }
            Target::Keys(names) => {
                let Some(w) = self.selected.and_then(|i| self.placements.get(i)) else {
                    return (Vec::new(), Vec::new());
                };
                w.parts
                    .iter()
                    .map(|(n, r)| (names.contains(n), inside(*r, w.rect)))
                    .fold((Vec::new(), Vec::new()), |(mut m, mut o), (is, r)| {
                        if is {
                            m.push(r)
                        } else {
                            o.push(r)
                        }
                        (m, o)
                    })
            }
        }
    }

    fn drop(&mut self, profile: &mut Value) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        if drag.released {
            return;
        }
        if drag.delta == Vec2::ZERO {
            self.drag = None;
            return;
        }
        drag.released = true;
        let (target, delta) = (drag.target.clone(), drag.delta);
        self.record(profile);
        match target {
            Target::Widget(i) => {
                let mut rects = self.current_rects(&profile["layout"]);
                if let Some(r) = rects.get_mut(i) {
                    r[0] += delta.x;
                    r[1] += delta.y;
                }
                pin(&mut profile["layout"], &rects);
            }
            Target::Keys(names) => {
                let path = self
                    .selected
                    .and_then(|i| widget_paths(&profile["layout"]).get(i).cloned());
                if let Some(path) = path {
                    set_key_offsets(&mut profile["layout"], &path, &names, Some(delta));
                }
            }
        }
    }

    /// Widget rects as the profile has them now: its `at` where set, else the last render.
    fn current_rects(&self, layout: &Value) -> Vec<Box4> {
        let paths = widget_paths(layout);
        self.placements
            .iter()
            .zip(&paths)
            .map(|(w, path)| {
                let at = tree::get(layout, path).and_then(|n| pair(&n["at"]));
                let [x, y] = at.unwrap_or([w.rect[0], w.rect[1]]);
                [x, y, w.rect[2], w.rect[3]]
            })
            .collect()
    }

    fn widget_at(&self, p: Vec2) -> Option<usize> {
        self.placements.iter().rposition(|w| contains(w.rect, p))
    }

    fn key_at(&self, p: Vec2) -> Option<String> {
        let w = self.placements.get(self.selected?)?;
        w.parts
            .iter()
            .rev()
            .find(|(_, r)| contains(inside(*r, w.rect), p))
            .map(|(n, _)| n.clone())
    }

    /// The selected key, or its whole group in Group mode.
    fn selected_keys(&self) -> Vec<String> {
        self.key
            .as_deref()
            .map_or(Vec::new(), |k| self.moving_keys(k))
    }

    fn moving_keys(&self, name: &str) -> Vec<String> {
        let parts = self
            .selected
            .and_then(|i| self.placements.get(i))
            .map_or(&[][..], |w| &w.parts);
        if self.groups {
            let group = keys::group(name);
            parts
                .iter()
                .map(|(n, _)| n)
                .filter(|n| keys::group(n) == group)
                .cloned()
                .collect()
        } else {
            vec![name.to_owned()]
        }
    }

    fn record(&mut self, profile: &Value) {
        self.undo.push(profile["layout"].clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn step(&mut self, profile: &mut Value, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(layout) = from.pop() {
            to.push(std::mem::replace(&mut profile["layout"], layout));
        }
    }
}

/// Widget paths in the order the scene builds widgets (depth first).
fn widget_paths(layout: &Value) -> Vec<Vec<usize>> {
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

/// Writes every widget's position, so moving one never reflows the rest.
fn pin(layout: &mut Value, rects: &[Box4]) {
    let paths = widget_paths(layout);
    if paths.len() != rects.len() {
        return;
    }
    let left = rects.iter().map(|r| r[0]).fold(f32::MAX, f32::min);
    let top = rects.iter().map(|r| r[1]).fold(f32::MAX, f32::min);
    for (path, r) in paths.iter().zip(rects) {
        if let Some(node) = tree::get_mut(layout, path).and_then(Value::as_object_mut) {
            node.insert(
                "at".into(),
                json!([(r[0] - left).round(), (r[1] - top).round()]),
            );
        }
    }
}

/// Moves `names` by `by`, or puts them back when `by` is `None`.
fn set_key_offsets(layout: &mut Value, path: &[usize], names: &[String], by: Option<Vec2>) {
    let Some(node) = tree::get_mut(layout, path).and_then(Value::as_object_mut) else {
        return;
    };
    let mut offsets = node
        .remove("key_offsets")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    for name in names {
        let old = offsets.get(name).and_then(pair).unwrap_or([0.0, 0.0]);
        let new = by.map_or([0.0, 0.0], |d| {
            [(old[0] + d.x).round(), (old[1] + d.y).round()]
        });
        if new == [0.0, 0.0] {
            offsets.remove(name);
        } else {
            offsets.insert(name.clone(), json!(new));
        }
    }
    if !offsets.is_empty() {
        node.insert("key_offsets".into(), Value::Object(offsets));
    }
}

fn has_positions(node: &Value) -> bool {
    match tree::children(node) {
        Some(children) => children.iter().any(has_positions),
        None => node.get("at").is_some() || node.get("key_offsets").is_some(),
    }
}

fn clear_positions(node: &mut Value) {
    match tree::children_mut(node) {
        Some(children) => children.iter_mut().for_each(clear_positions),
        None => {
            if let Some(map) = node.as_object_mut() {
                map.remove("at");
                map.remove("key_offsets");
            }
        }
    }
}

fn pair(value: &Value) -> Option<[f32; 2]> {
    let a = value.as_array()?;
    Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
}

fn bounds(placements: &[Placement]) -> Vec2 {
    placements.iter().fold(Vec2::ZERO, |size, w| {
        vec2(
            size.x.max(w.rect[0] + w.rect[2]),
            size.y.max(w.rect[1] + w.rect[3]),
        )
    })
}

fn union(rects: &[Box4]) -> Option<Box4> {
    let first = *rects.first()?;
    Some(rects.iter().fold(first, |u, r| {
        let (l, t) = (u[0].min(r[0]), u[1].min(r[1]));
        let (rr, b) = (
            (u[0] + u[2]).max(r[0] + r[2]),
            (u[1] + u[3]).max(r[1] + r[3]),
        );
        [l, t, rr - l, b - t]
    }))
}

/// A part rect moved from its widget's top-left to the overlay's.
fn inside(part: Box4, widget: Box4) -> Box4 {
    [part[0] + widget[0], part[1] + widget[1], part[2], part[3]]
}

fn contains(r: Box4, p: Vec2) -> bool {
    p.x >= r[0] && p.x <= r[0] + r[2] && p.y >= r[1] && p.y <= r[1] + r[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Value {
        json!({ "column": [
            { "widget": "mouse-movement" },
            { "row": [{ "widget": "keyboard" }, { "widget": "mouse" }] },
        ]})
    }

    fn placements() -> Vec<Placement> {
        let keys = vec![
            ("KeyQ".to_owned(), [10.0, 10.0, 40.0, 40.0]),
            ("KeyW".to_owned(), [54.0, 10.0, 40.0, 40.0]),
            ("Digit1".to_owned(), [10.0, 60.0, 40.0, 40.0]),
        ];
        vec![
            Placement {
                rect: [0.0, 0.0, 200.0, 100.0],
                parts: Vec::new(),
            },
            Placement {
                rect: [0.0, 110.0, 300.0, 150.0],
                parts: keys,
            },
            Placement {
                rect: [310.0, 140.0, 100.0, 120.0],
                parts: Vec::new(),
            },
        ]
    }

    fn state() -> ArrangeState {
        ArrangeState {
            placements: placements(),
            ..ArrangeState::default()
        }
    }

    #[test]
    fn widget_paths_follow_scene_order() {
        assert_eq!(
            widget_paths(&layout()),
            vec![vec![0], vec![1, 0], vec![1, 1]]
        );
    }

    #[test]
    fn pinning_writes_every_widget_from_the_top_left_one() {
        let mut l = layout();
        let mut rects: Vec<Box4> = placements().iter().map(|p| p.rect).collect();
        rects[0][0] = -20.0;
        pin(&mut l, &rects);
        assert_eq!(l["column"][0]["at"], json!([0.0, 0.0]));
        assert_eq!(l["column"][1]["row"][0]["at"], json!([20.0, 110.0]));
        assert_eq!(l["column"][1]["row"][1]["at"], json!([330.0, 140.0]));
        assert!(has_positions(&l));
        clear_positions(&mut l);
        assert_eq!(l, layout());
    }

    #[test]
    fn key_offsets_add_up_and_vanish_at_zero() {
        let mut l = layout();
        let path = [1, 0];
        let q = vec!["KeyQ".to_owned()];
        set_key_offsets(&mut l, &path, &q, Some(vec2(8.0, -4.0)));
        set_key_offsets(&mut l, &path, &q, Some(vec2(4.0, 0.0)));
        assert_eq!(
            l["column"][1]["row"][0]["key_offsets"],
            json!({ "KeyQ": [12.0, -4.0] })
        );
        set_key_offsets(&mut l, &path, &q, Some(vec2(-12.0, 4.0)));
        assert_eq!(l, layout());
    }

    #[test]
    fn widgets_snap_to_edges_then_grid() {
        let s = state();
        // Mouse left edge 3 px from the keyboard's right edge (300): lines up with it.
        let (delta, guides) = s.snapped(&Target::Widget(2), vec2(-13.0, 0.0), 1.0);
        assert_eq!(delta.x, -10.0);
        assert!(guides.contains(&Guide::X(300.0)));
        // Far from every edge: the left edge lands on the grid.
        let (delta, _) = s.snapped(&Target::Widget(2), vec2(-50.0, 0.0), 1.0);
        assert_eq!((310.0 + delta.x) % GRID, 0.0);
        let free = ArrangeState {
            snap: false,
            ..state()
        };
        assert_eq!(
            free.snapped(&Target::Widget(2), vec2(-13.0, 3.0), 1.0).0,
            vec2(-13.0, 3.0)
        );
    }

    #[test]
    fn keys_stay_inside_their_keyboard() {
        let s = ArrangeState {
            selected: Some(1),
            snap: false,
            ..state()
        };
        let (delta, _) = s.snapped(&Target::Keys(vec!["KeyQ".into()]), vec2(-50.0, -50.0), 1.0);
        assert_eq!(delta, vec2(-10.0, -10.0));
    }

    #[test]
    fn group_mode_moves_the_whole_group() {
        let s = ArrangeState {
            selected: Some(1),
            groups: true,
            ..state()
        };
        assert_eq!(
            s.moving_keys("KeyW"),
            vec!["KeyQ".to_owned(), "KeyW".to_owned()]
        );
        let single = ArrangeState {
            selected: Some(1),
            ..state()
        };
        assert_eq!(single.moving_keys("KeyW"), vec!["KeyW".to_owned()]);
    }

    #[test]
    fn undo_and_redo_swap_layouts() {
        let mut s = state();
        let mut profile = json!({ "layout": layout() });
        s.record(&profile);
        profile["layout"]["column"][0]["at"] = json!([5.0, 5.0]);
        let moved = profile["layout"].clone();
        s.step(&mut profile, true);
        assert_eq!(profile["layout"], layout());
        s.step(&mut profile, false);
        assert_eq!(profile["layout"], moved);
    }
}
