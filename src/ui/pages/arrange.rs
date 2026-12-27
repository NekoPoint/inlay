//! The Widgets canvas of the profile editor: add, drag and remove widgets and edit their options,
//! or drag single keys and key groups, drawn by the overlay's own renderer. Positions are saved in the profile in logical px (`at` on a
//! widget, `key_offsets` on the keyboard), so monitor size and Windows scaling don't change them.

use crate::lang::t;
use crate::tr;
use std::time::{Duration, Instant};

use egui::epaint::StrokeKind;
use egui::{
    Color32, ColorImage, CursorIcon, Key, Modifiers, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use serde_json::{Value, json};

use super::{
    ACCENT, BORDER, BORDER_STRONG, DANGER, FAINT, HEADING, MUTED, R_CARD, S1, S2, S3, SMALL, STAGE,
    TEXT, card, fields, icon, icon_button, keys, muted, pro, segmented, semibold, toggle,
    tool_button,
};
use crate::scene::Placement;
use crate::ui::host::{Command, Outcome, Reply};
use crate::ui::schema::{Forms, humanize};
use crate::ui::tree;

const GRID: f32 = 8.0;
/// Screen px around a widget's corner that grab its size handle.
const HANDLE_REACH: f32 = 12.0;
/// Keys move in finer steps than widgets.
const KEY_STEP: f32 = 4.0;
/// Screen px within which an edge snaps to a guide.
const GUIDE_REACH: f32 = 6.0;
const RENDER_DEBOUNCE: Duration = Duration::from_millis(60);
const UNDO_LIMIT: usize = 100;
const INSPECTOR_WIDTH: f32 = 340.0;
const CANVAS_MAX_HEIGHT: f32 = 520.0;
const PAD: f32 = 24.0;

/// x, y, width, height in logical px.
type Box4 = [f32; 4];

pub struct ArrangeState {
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
    /// How many monitors there are; with one there is nothing to tick.
    pub(super) screens: usize,
    /// Widgets selected along with `selected`.
    pub(super) also: Vec<usize>,
    /// Pro mode: a click on a key or a button opens its own options.
    pro: bool,
    /// Keys picked together with Shift-click.
    picked: Vec<String>,
    /// The mouse button being set up in pro mode.
    button: usize,
    /// Editing the keys of the selected keyboard.
    pub(super) keys: bool,
    groups: bool,
    key: Option<String>,
    drag: Option<Drag>,
    /// The layout before each change, and the screen offset where the change moved it (else null).
    undo: Vec<(Value, Value)>,
    redo: Vec<(Value, Value)>,
    /// The last drag moved the whole overlay instead of the widgets against each other.
    moved_overlay: bool,
    /// An options control is being dragged or typed in: one undo step for the whole gesture.
    editing: bool,
    /// The widget whose options changed: its neighbors follow its new size.
    follow: Option<usize>,
}

impl Default for ArrangeState {
    fn default() -> Self {
        Self {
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
            screens: 1,
            also: Vec::new(),
            pro: false,
            picked: Vec::new(),
            button: 0,
            keys: false,
            groups: false,
            key: None,
            drag: None,
            undo: Vec::new(),
            redo: Vec::new(),
            moved_overlay: false,
            editing: false,
            follow: None,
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
    /// The corner handle of a widget: dragging it sets the widget's size.
    Size(usize),
    /// Several selected widgets moving together.
    Group(Vec<usize>),
    /// A frame pulled over empty canvas, from where it started.
    Frame(Vec2),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Guide {
    X(f32),
    Y(f32),
}

impl ArrangeState {
    #[cfg(test)]
    pub(super) fn open_pro(&mut self, key: &str) {
        (self.pro, self.keys, self.selected) = (true, true, Some(1));
        self.key = Some(key.to_owned());
    }

    #[cfg(test)]
    pub(super) fn open_pro_mouse(&mut self, widget: usize) {
        (self.pro, self.selected) = (true, Some(widget));
    }

    /// For another profile: keeps the mode and the toggles.
    pub fn reset(&mut self) {
        *self = Self {
            grid: self.grid,
            snap: self.snap,
            pro: self.pro,
            screens: self.screens,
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

    pub fn show(&mut self, ui: &mut Ui, profile: &mut Value, forms: &Forms) -> Option<Command> {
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
            let old = std::mem::replace(&mut self.placements, placements);
            if let Some(i) = self.follow {
                follow(&mut profile["layout"], &old, &self.placements, i);
                if !self.editing {
                    self.follow = None;
                }
            }
            if self.drag.as_ref().is_some_and(|d| d.sent) {
                self.drag = None;
            }
            if self.selected.is_some_and(|i| i >= self.placements.len()) {
                self.selected = None;
                self.keys = false;
            }
        }
        if tree::widget_count(&profile["layout"]) == 0 {
            self.placements.clear();
            self.texture = None;
            self.selected = None;
        }
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            self.editing = false;
        }
        let command = self.request(ui, profile);
        card(ui, "", |ui| {
            self.toolbar(ui, profile, forms);
            ui.add_space(S3);
            if ui.available_width() >= 760.0 {
                ui.horizontal_top(|ui| {
                    let width = ui.available_width() - INSPECTOR_WIDTH - S3;
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.canvas(ui, profile);
                    });
                    ui.add_space(S3);
                    ui.vertical(|ui| {
                        ui.set_width(INSPECTOR_WIDTH);
                        egui::ScrollArea::vertical()
                            .id_salt("inspector")
                            .max_height(CANVAS_MAX_HEIGHT)
                            .show(ui, |ui| self.inspector(ui, profile, forms));
                    });
                });
            } else {
                self.canvas(ui, profile);
                ui.add_space(S3);
                self.inspector(ui, profile, forms);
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

    fn toolbar(&mut self, ui: &mut Ui, profile: &mut Value, forms: &Forms) {
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            let ready = self.in_step(&profile["layout"]);
            ui.add_enabled_ui(ready, |ui| {
                ui.menu_button(t("+ Add"), |ui| {
                    for (name, _) in &forms.widgets {
                        if ui.button(t(&humanize(name))).clicked() {
                            self.add_widget(profile, name);
                            ui.close();
                        }
                    }
                });
            });
            ui.add_space(S3);
            let undo = ui
                .add_enabled(!self.undo.is_empty(), tool_button(icon::UNDO, TEXT))
                .on_hover_text(t("Undo (Ctrl+Z)"));
            if undo.clicked() {
                self.step(profile, true);
            }
            let redo = ui
                .add_enabled(!self.redo.is_empty(), tool_button(icon::REDO, TEXT))
                .on_hover_text(t("Redo (Ctrl+Y)"));
            if redo.clicked() {
                self.step(profile, false);
            }
            ui.add_space(S3);
            ui.add(toggle(&mut self.grid));
            ui.label(t("Grid"));
            ui.add_space(S2);
            ui.add(toggle(&mut self.snap))
                .on_hover_text(t("Snap to the grid and to other items' edges and centers"));
            ui.label(t("Snap"));
            ui.add_space(S3);
            if ui
                .add(toggle(&mut self.pro))
                .on_hover_text(t("Set up every key and mouse button on its own"))
                .changed()
                && !self.pro
            {
                self.keys = false;
                self.picked.clear();
            }
            ui.label(t("Pro mode"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let layout = &profile["layout"];
                let reset = ui
                    .add_enabled(
                        has_positions(layout),
                        icon_button(icon::RESET, t("Reset layout")),
                    )
                    .on_hover_text(t(
                        "Back to the automatic arrangement, every key in its place",
                    ));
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
        if tree::widget_count(&profile["layout"]) == 0 {
            // With several screens an empty one is normal, and the switch above says what to do.
            if self.screens > 1 {
                return;
            }
            ui.label(
                RichText::new(t(
                    "Add at least one widget: an empty layout can't be shown or saved.",
                ))
                .color(DANGER),
            );
            return;
        }
        if self.moved_overlay {
            let [x, y] = pair(&profile["offset"]).unwrap_or([20.0, 20.0]);
            ui.label(
                muted(tr!("Everything moved together, so the overlay moved on your screen: offset {} , {}.", x, y))
                .size(SMALL),
            );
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
                t("Rendering…"),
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
            let handle = self.selected.filter(|i| {
                !self.keys
                    && self.placements.get(*i).is_some_and(|w| {
                        let corner = vec2(w.rect[0] + w.rect[2], w.rect[1] + w.rect[3]);
                        (p - corner).length() <= HANDLE_REACH / k
                    })
            });
            let target = if let Some(i) = handle {
                Some(Target::Size(i))
            } else if self.keys {
                self.key_at(p).map(|name| {
                    self.key = Some(name.clone());
                    Target::Keys(self.moving_keys(&name))
                })
            } else {
                Some(match self.widget_at(p) {
                    Some(i) if self.selection().contains(&i) && !self.also.is_empty() => {
                        Target::Group(self.selection())
                    }
                    Some(i) => {
                        self.selected = Some(i);
                        self.also.clear();
                        Target::Widget(i)
                    }
                    None => Target::Frame(p),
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
            let shift = ui.input(|i| i.modifiers.shift);
            self.click(p, shift);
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
        } else if let Some(at) = response.hover_pos()
            && !self.keys
            && self
                .selected
                .and_then(|i| self.placements.get(i))
                .is_some_and(|w| at.distance(screen(w.rect).max) <= HANDLE_REACH)
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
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
            _ => (None, &[][..], Vec2::ZERO),
        };
        let group: Vec<usize> = match &self.drag {
            Some(Drag {
                target: Target::Group(list),
                ..
            }) => list.clone(),
            _ => Vec::new(),
        };
        let group_by = self.drag.as_ref().map_or(Vec2::ZERO, |d| d.delta);
        let moved_by = |i: usize| {
            if moved_widget == Some(i) {
                delta * k
            } else if group.contains(&i) {
                group_by * k
            } else {
                Vec2::ZERO
            }
        };
        // While the handle is dragged the widget is shown stretched to the size it will get.
        let resize = match &self.drag {
            Some(Drag {
                target: Target::Size(i),
                delta,
                ..
            }) => Some((*i, *delta)),
            _ => None,
        };
        let sized = |i: usize, r: Box4| match resize {
            Some((j, delta)) if i == j => {
                let by = stretch(r, delta);
                [r[0], r[1], r[2] * by, r[3] * by]
            }
            _ => r,
        };
        for (i, w) in self.placements.iter().enumerate() {
            let shift = moved_by(i);
            let dim = self.keys && self.selected != Some(i);
            let tint = if dim {
                Color32::from_white_alpha(70)
            } else {
                Color32::WHITE
            };
            painter.image(
                texture.id(),
                screen(sized(i, w.rect)).translate(shift),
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
            let paths = widget_paths(&profile["layout"]);
            for (i, w) in self.placements.iter().enumerate() {
                let shift = moved_by(i);
                let at = screen(sized(i, w.rect)).translate(shift);
                // These draw nothing until the mouse moves: show where they are.
                let name = paths
                    .get(i)
                    .and_then(|p| tree::get(&profile["layout"], p))
                    .and_then(|n| n["widget"].as_str());
                if let Some(name) = name.filter(|n| {
                    matches!(*n, "mouse-movement" | "mouse-flick")
                        || (*n == "keyboard" && w.parts.is_empty())
                }) {
                    painter.rect_stroke(at, 3, Stroke::new(1.0, BORDER), StrokeKind::Outside);
                    painter.text(
                        at.center(),
                        egui::Align2::CENTER_CENTER,
                        t(&humanize(name)),
                        egui::FontId::proportional(SMALL),
                        MUTED,
                    );
                }
                if self.selected == Some(i) || self.also.contains(&i) {
                    painter.rect_stroke(at, 3, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
                } else if self.drag.is_none() && hover.is_some_and(|p| contains(w.rect, p)) {
                    painter.rect_stroke(at, 3, Stroke::new(1.0, MUTED), StrokeKind::Outside);
                }
            }
        }
        if let Some(Drag {
            target: Target::Frame(from),
            raw,
            released: false,
            ..
        }) = &self.drag
        {
            let frame = Rect::from_two_pos(origin + *from * k, origin + (*from + *raw) * k);
            painter.rect_filled(frame, 2, ACCENT.gamma_multiply(0.12));
            painter.rect_stroke(frame, 2, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
        }
        if !self.keys
            && self.also.is_empty()
            && let Some(i) = self.selected
            && let Some(w) = self.placements.get(i)
        {
            let corner = screen(sized(i, w.rect)).max;
            painter.circle(corner, 6.0, ACCENT, Stroke::new(1.5, STAGE));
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
                t("Drag a key, or switch to Group to move its whole group. Esc goes back to widgets.")
            } else {
                t("Click a widget for its options, drag to move. Shift-click or drag a frame to select several. Double-click the keyboard to move its keys.")
            })
            .size(SMALL),
        );
    }

    /// Every selected widget.
    fn selection(&self) -> Vec<usize> {
        self.selected
            .into_iter()
            .chain(self.also.iter().copied())
            .collect()
    }

    /// Shift-click: in or out of the selection.
    fn toggle_selected(&mut self, i: usize) {
        if self.selected == Some(i) {
            self.selected = self.also.pop();
        } else if let Some(at) = self.also.iter().position(|j| *j == i) {
            self.also.remove(at);
        } else if self.selected.is_none() {
            self.selected = Some(i);
        } else {
            self.also.push(i);
        }
    }

    fn select(&mut self, list: &[usize]) {
        self.selected = list.first().copied();
        self.also = list.iter().skip(1).copied().collect();
    }

    /// A click on the canvas at `p`: picks a widget, or in keys mode a key.
    fn click(&mut self, p: Vec2, shift: bool) {
        if !self.keys {
            let hit = self.widget_at(p);
            if shift {
                if let Some(i) = hit {
                    self.toggle_selected(i);
                }
                return;
            }
            self.also.clear();
            self.selected = hit;
            if self.pro
                && self
                    .selected
                    .is_some_and(|i| !self.placements[i].parts.is_empty())
            {
                self.keys = true;
                self.key = self.key_at(p);
                self.picked.clear();
            }
            return;
        }
        let hit = self.key_at(p);
        // Pro mode has no "Done" step: clicking another widget just goes to it.
        if hit.is_none()
            && self.pro
            && let Some(other) = self.widget_at(p)
            && Some(other) != self.selected
        {
            self.keys = false;
            self.picked.clear();
            self.click(p, false);
            return;
        }
        match hit {
            Some(name) if shift => {
                if self.picked.is_empty() {
                    self.picked.extend(self.key.clone());
                }
                match self.picked.iter().position(|k| *k == name) {
                    Some(i) => {
                        self.picked.remove(i);
                    }
                    None => self.picked.push(name.clone()),
                }
                self.key = self.picked.last().cloned();
            }
            hit => {
                self.picked.clear();
                self.key = hit;
            }
        }
    }

    fn inspector(&mut self, ui: &mut Ui, profile: &mut Value, forms: &Forms) {
        self.also.retain(|i| *i < self.placements.len());
        if !self.also.is_empty() {
            self.group_inspector(ui, profile);
            return;
        }
        let Some(i) = self.selected.filter(|i| *i < self.placements.len()) else {
            ui.label(muted(t("Click a widget to change it.")));
            return;
        };
        let paths = widget_paths(&profile["layout"]);
        let Some(path) = paths.get(i).cloned() else {
            return;
        };
        let node = tree::get(&profile["layout"], &path)
            .cloned()
            .unwrap_or(Value::Null);
        let name = t(&humanize(node["widget"].as_str().unwrap_or_default())).to_owned();
        if self.keys {
            self.key_inspector(ui, profile, &path, forms);
            return;
        }
        ui.label(semibold(&name, HEADING));
        let rect = self.placements[i].rect;
        ui.label(muted(tr!("{} × {} px", rect[2].round(), rect[3].round())).size(SMALL));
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
            pin(&mut profile["layout"], &rects, &self.placements);
        }
        ui.add_space(S2);
        self.size_and_opacity(ui, profile, &[i]);
        if self.screens > 1 {
            ui.add_space(S2);
            self.screen_ticks(ui, profile, &path);
        }
        if !self.placements[i].parts.is_empty() {
            ui.add_space(S2);
            if ui
                .add(icon_button(icon::KEYBOARD, t("Move keys")))
                .clicked()
            {
                self.keys = true;
                self.key = None;
            }
        }
        if self.pro && node["widget"] == "mouse" {
            ui.add_space(S3);
            self.button_options(ui, profile, &path, forms);
        }
        ui.add_space(S3);
        self.options(ui, profile, &path, i, forms);
        ui.add_space(S3);
        let ready = self.in_step(&profile["layout"]);
        if ui
            .add_enabled(ready, icon_button(icon::CLOSE, t("Delete widget")))
            .clicked()
        {
            self.remove_widget(profile, i);
        }
    }

    fn options(
        &mut self,
        ui: &mut Ui,
        profile: &mut Value,
        path: &[usize],
        i: usize,
        forms: &Forms,
    ) {
        let before = profile["layout"].clone();
        let Some(node) = tree::get_mut(&mut profile["layout"], path) else {
            return;
        };
        let name = node["widget"].as_str().unwrap_or_default().to_owned();
        match (forms.widget(&name), node.as_object_mut()) {
            (Some(specs), Some(map)) => fields::form(ui, ("widget", path), specs, map, |_| None),
            _ => {
                ui.label(RichText::new(tr!("Unknown widget \"{}\".", name)).color(DANGER));
            }
        }
        if self.track(profile, before) {
            self.follow = Some(i);
        }
    }

    /// Size and opacity of `widgets`, shown from the first and set on all of them.
    fn size_and_opacity(&mut self, ui: &mut Ui, profile: &mut Value, widgets: &[usize]) {
        let shared = shared_opacity(profile);
        let all = widget_paths(&profile["layout"]);
        let paths: Vec<&Vec<usize>> = widgets.iter().filter_map(|i| all.get(*i)).collect();
        let Some(first) = paths.first().and_then(|p| tree::get(&profile["layout"], p)) else {
            return;
        };
        let mut size = (size_of(first) * 100.0).round() as u32;
        let mut opacity = (first["opacity"].as_f64().unwrap_or(shared) * 100.0).round() as u32;
        let (mut resized, mut faded) = (false, false);
        ui.spacing_mut().slider_width = 150.0;
        ui.horizontal(|ui| {
            ui.label(t("Size"));
            let slider = egui::Slider::new(&mut size, 30..=300).suffix("%");
            resized = ui.add(slider).changed();
        });
        ui.horizontal(|ui| {
            ui.label(t("Opacity"));
            let slider = egui::Slider::new(&mut opacity, 10..=100).suffix("%");
            faded = ui
                .add(slider)
                .on_hover_text(t("100 % = nothing shows through"))
                .changed();
        });
        let before = profile["layout"].clone();
        for path in &paths {
            let Some(node) = tree::get_mut(&mut profile["layout"], path) else {
                continue;
            };
            if resized {
                set_size(node, size as f32 / 100.0);
            }
            if faded && let Some(map) = node.as_object_mut() {
                map.insert("opacity".into(), (f64::from(opacity) / 100.0).into());
            }
        }
        if self.track(profile, before) && resized {
            self.follow = widgets.first().copied();
        }
    }

    /// Which monitors this widget is on.
    fn screen_ticks(&mut self, ui: &mut Ui, profile: &mut Value, path: &[usize]) {
        let here = profile["monitor"].as_u64().unwrap_or(0) as usize;
        let before = profile["layout"].clone();
        let Some(node) = tree::get_mut(&mut profile["layout"], path) else {
            return;
        };
        let mut list: Vec<usize> = match node["screens"].as_array() {
            Some(list) => list
                .iter()
                .filter_map(|v| v.as_u64().map(|v| v as usize))
                .collect(),
            None => vec![here],
        };
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Show on"));
            for monitor in 0..self.screens {
                let mut on = list.contains(&monitor);
                // Unticking the last one would be Delete.
                let last = on && list.len() == 1;
                if ui
                    .add_enabled(
                        !last,
                        egui::Checkbox::new(&mut on, tr!("Screen {}", monitor + 1)),
                    )
                    .changed()
                {
                    changed = true;
                    if on {
                        list.push(monitor);
                    } else {
                        list.retain(|m| *m != monitor);
                    }
                }
            }
        });
        if changed && let Some(map) = node.as_object_mut() {
            list.sort_unstable();
            map.insert("screens".into(), json!(list));
        }
        self.track(profile, before);
    }

    /// What several widgets can be set to at once.
    fn group_inspector(&mut self, ui: &mut Ui, profile: &mut Value) {
        let list = self.selection();
        ui.label(semibold(tr!("{} widgets", list.len()), HEADING));
        ui.label(muted(t("Drag any of them to move them together.")).size(SMALL));
        ui.add_space(S2);
        self.size_and_opacity(ui, profile, &list);
        ui.add_space(S3);
        let ready = self.in_step(&profile["layout"]);
        if ui
            .add_enabled(ready, icon_button(icon::CLOSE, t("Delete widgets")))
            .clicked()
        {
            self.remove_selected(profile);
        }
    }

    /// Records `before` as one undo step if an options control changed the layout.
    fn track(&mut self, profile: &Value, before: Value) -> bool {
        if profile["layout"] == before {
            return false;
        }
        if !self.editing {
            self.record_layout(before);
        }
        self.editing = true;
        true
    }

    fn key_options(&mut self, ui: &mut Ui, profile: &mut Value, path: &[usize], forms: &Forms) {
        let names = self.selected_keys();
        let Some(first) = self.key.clone().filter(|_| !names.is_empty()) else {
            ui.label(muted(t("Click a key to set it up. Shift-click picks several.")).size(SMALL));
            return;
        };
        let before = profile["layout"].clone();
        let Some(node) = tree::get_mut(&mut profile["layout"], path) else {
            return;
        };
        pro::key_form(ui, node, &first, &names, forms);
        self.track(profile, before);
    }

    fn button_options(&mut self, ui: &mut Ui, profile: &mut Value, path: &[usize], forms: &Forms) {
        let before = profile["layout"].clone();
        let Some(node) = tree::get_mut(&mut profile["layout"], path) else {
            return;
        };
        pro::button_form(ui, node, &mut self.button, forms);
        self.track(profile, before);
    }

    /// The last render shows exactly the widgets of the profile.
    fn in_step(&self, layout: &Value) -> bool {
        widget_paths(layout).len() == self.placements.len()
    }

    fn add_widget(&mut self, profile: &mut Value, name: &str) {
        self.record(profile);
        self.follow = None;
        let Some(map) = profile.as_object_mut() else {
            return;
        };
        let layout = map
            .entry("layout")
            .or_insert_with(|| json!({ "column": [] }));
        let mut node = tree::new_widget(name);
        if !self.placements.is_empty() {
            let rects = self.current_rects(layout);
            pin(layout, &rects, &self.placements);
            // `pin` moved the top-left widget to 0, 0.
            if let Some([_, _, w, _]) = union(&rects) {
                node["at"] = json!([(w + GRID).round(), 0.0]);
            }
        }
        if tree::children(layout).is_none() {
            let only = layout.take();
            *layout = json!({ "column": [only] });
        }
        if let Some(list) = tree::children_mut(layout) {
            list.push(node);
        }
        self.selected = Some(widget_paths(layout).len() - 1);
        self.keys = false;
    }

    /// Removes every selected widget as one undo step.
    fn remove_selected(&mut self, profile: &mut Value) {
        let mut list = self.selection();
        list.sort_unstable_by(|a, b| b.cmp(a));
        let steps = self.undo.len();
        for i in list {
            self.remove_widget(profile, i);
        }
        self.undo.truncate(steps + 1);
        self.also.clear();
    }

    fn remove_widget(&mut self, profile: &mut Value, i: usize) {
        let Some(path) = widget_paths(&profile["layout"]).get(i).cloned() else {
            return;
        };
        self.record(profile);
        let rects = self.current_rects(&profile["layout"]);
        pin(&mut profile["layout"], &rects, &self.placements);
        if path.is_empty() {
            profile["layout"] = json!({ "column": [] });
        } else {
            tree::remove(&mut profile["layout"], &path);
        }
        self.placements.remove(i);
        self.selected = None;
        self.follow = None;
        self.keys = false;
    }

    fn key_inspector(&mut self, ui: &mut Ui, profile: &mut Value, path: &[usize], forms: &Forms) {
        ui.label(semibold(t("Keyboard keys"), HEADING));
        ui.add_space(S2);
        let mut mode = self.groups as usize;
        if segmented(ui, &mut mode, &[t("Key"), t("Group")]) {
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
            let title = if self.picked.len() > 1 {
                tr!("{} keys", self.picked.len())
            } else if self.groups {
                tr!("{} · {} keys", t(keys::group(&key)), selected.len())
            } else {
                key.clone()
            };
            ui.label(RichText::new(title).color(TEXT));
            let moved =
                pair(&offsets.get(&key).cloned().unwrap_or(Value::Null)).unwrap_or([0.0, 0.0]);
            ui.label(muted(tr!("Moved {} , {} px", moved[0], moved[1])).size(SMALL));
            ui.add_space(S2);
            let any = selected.iter().any(|k| offsets.contains_key(k));
            let label = if selected.len() > 1 {
                t("Put these keys back")
            } else {
                t("Put this key back")
            };
            if ui
                .add_enabled(any, icon_button(icon::RESET, label))
                .clicked()
            {
                self.record(profile);
                set_key_offsets(&mut profile["layout"], path, &selected, None);
            }
        } else {
            ui.label(muted(t("Click a key to select it.")));
        }
        ui.add_space(S2);
        if ui
            .add_enabled(
                !offsets.is_empty(),
                icon_button(icon::RESET, t("Put all keys back")),
            )
            .clicked()
        {
            self.record(profile);
            let all: Vec<String> = offsets.keys().cloned().collect();
            set_key_offsets(&mut profile["layout"], path, &all, None);
        }
        if self.pro {
            ui.add_space(S3);
            self.key_options(ui, profile, path, forms);
        }
        ui.add_space(S2);
        let done = if self.pro {
            t("Keyboard options")
        } else {
            t("Done")
        };
        if ui.button(done).clicked() {
            self.keys = false;
            self.key = None;
            self.picked.clear();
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
        if !self.keys
            && self.selected.is_some()
            && self.in_step(&profile["layout"])
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
        {
            self.remove_selected(profile);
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
                    self.pin_flow(&mut profile["layout"]);
                    let by = nudge / own_size(&profile["layout"], &path);
                    set_key_offsets(&mut profile["layout"], &path, &names, Some(by));
                }
            }
        } else {
            self.record(profile);
            let list = self.selection();
            self.shift(profile, &list, nudge);
        }
    }

    /// Snapped move for `raw` pointer travel, and the guides it lines up with.
    fn snapped(&self, target: &Target, raw: Vec2, k: f32) -> (Vec2, Vec<Guide>) {
        if matches!(target, Target::Size(_) | Target::Frame(_)) {
            return (raw, Vec::new());
        }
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
                } else if matches!(target, Target::Widget(_) | Target::Group(_)) {
                    delta[axis] =
                        ((moving[axis] + delta[axis]) / GRID).round() * GRID - moving[axis];
                } else {
                    delta[axis] = (delta[axis] / KEY_STEP).round() * KEY_STEP;
                }
            }
        }
        (vec2(delta[0], delta[1]), guides)
    }

    /// Rects that move with `target`, and the ones to line up with, from the overlay's top-left.
    fn split(&self, target: &Target) -> (Vec<Box4>, Vec<Box4>) {
        match target {
            Target::Size(_) | Target::Frame(_) => (Vec::new(), Vec::new()),
            Target::Group(list) => {
                let (mut moving, mut others) = (Vec::new(), Vec::new());
                for (j, w) in self.placements.iter().enumerate() {
                    if list.contains(&j) {
                        moving.push(w.rect)
                    } else {
                        others.push(w.rect)
                    }
                }
                (moving, others)
            }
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
        // A frame changes what is selected, not the profile.
        if let Target::Frame(from) = drag.target {
            let to = from + drag.raw;
            let (a, b) = (from.min(to), from.max(to));
            self.drag = None;
            let inside: Vec<usize> = self
                .placements
                .iter()
                .enumerate()
                .filter(|(_, w)| {
                    let [x, y, w, h] = w.rect;
                    x < b.x && x + w > a.x && y < b.y && y + h > a.y
                })
                .map(|(i, _)| i)
                .collect();
            self.select(&inside);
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
            Target::Frame(_) => {}
            Target::Group(list) => self.shift(profile, &list, delta),
            Target::Size(i) => {
                let path = widget_paths(&profile["layout"]).get(i).cloned();
                if let Some(path) = path
                    && let Some(w) = self.placements.get(i)
                    && let Some(node) = tree::get_mut(&mut profile["layout"], &path)
                {
                    let size = size_of(node) * stretch(w.rect, delta);
                    set_size(node, (size * 100.0).round() / 100.0);
                    self.follow = Some(i);
                }
            }
            Target::Widget(i) => self.shift(profile, &[i], delta),
            Target::Keys(names) => {
                let path = self
                    .selected
                    .and_then(|i| widget_paths(&profile["layout"]).get(i).cloned());
                if let Some(path) = path {
                    self.pin_flow(&mut profile["layout"]);
                    let by = delta / own_size(&profile["layout"], &path);
                    set_key_offsets(&mut profile["layout"], &path, &names, Some(by));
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
                let [x, y] = at.map_or([w.rect[0], w.rect[1]], |[x, y]| {
                    [x - w.inset[0], y - w.inset[1]]
                });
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

    /// The Shift-picked keys, else the selected one, or its whole group in Group mode.
    fn selected_keys(&self) -> Vec<String> {
        if !self.picked.is_empty() {
            return self.picked.clone();
        }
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

    /// Moves `list` by `delta`. Widgets are placed against each other, so moving all of them
    /// together means moving the overlay on the screen.
    fn shift(&mut self, profile: &mut Value, list: &[usize], delta: Vec2) {
        let all = list.len() >= self.placements.len();
        self.moved_overlay = all;
        if all {
            let anchor = profile["anchor"]
                .as_str()
                .unwrap_or("bottom-left")
                .to_owned();
            let scale = profile["scale"].as_f64().unwrap_or(1.0) as f32;
            let [x, y] = pair(&profile["offset"]).unwrap_or([20.0, 20.0]);
            // The offset counts inward from the anchor corner.
            let flip_x = if anchor.ends_with("right") { -1.0 } else { 1.0 };
            let flip_y = if anchor.starts_with("bottom") {
                -1.0
            } else {
                1.0
            };
            let offset = [
                (x + flip_x * delta.x * scale).round(),
                (y + flip_y * delta.y * scale).round(),
            ];
            // `record` ran before this; its step now has to give the offset back too.
            if let Some(step) = self.undo.last_mut() {
                step.1 = json!([x, y]);
            }
            if let Some(map) = profile.as_object_mut() {
                map.insert("offset".into(), json!(offset));
            }
            return;
        }
        let mut rects = self.current_rects(&profile["layout"]);
        for (i, r) in rects.iter_mut().enumerate() {
            if list.contains(&i) {
                r[0] += delta.x;
                r[1] += delta.y;
            }
        }
        pin(&mut profile["layout"], &rects, &self.placements);
    }

    fn pin_flow(&self, layout: &mut Value) {
        if !has_at(layout) {
            let rects = self.current_rects(layout);
            pin(layout, &rects, &self.placements);
        }
    }

    fn record(&mut self, profile: &Value) {
        self.follow = None;
        self.record_layout(profile["layout"].clone());
    }

    fn record_layout(&mut self, layout: Value) {
        self.undo.push((layout, Value::Null));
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
        self.follow = None;
        self.moved_overlay = false;
        if let Some((layout, offset)) = from.pop() {
            let now = std::mem::replace(&mut profile["layout"], layout);
            let mut there = Value::Null;
            if !offset.is_null() {
                there = json!(pair(&profile["offset"]).unwrap_or([20.0, 20.0]));
                if let Some(map) = profile.as_object_mut() {
                    map.insert("offset".into(), offset);
                }
            }
            to.push((now, there));
        }
    }
}

/// What a widget without its own `opacity` is drawn at: the profile's, the fainter of the two.
pub(super) fn shared_opacity(profile: &Value) -> f64 {
    let base = profile["opacity"].as_f64().unwrap_or(0.6);
    base.min(profile["highlight_opacity"].as_f64().unwrap_or(base))
}

fn size_of(node: &Value) -> f32 {
    node["size"].as_f64().unwrap_or(1.0) as f32
}

fn own_size(layout: &Value, path: &[usize]) -> f32 {
    tree::get(layout, path).map_or(1.0, size_of)
}

/// 100 % isn't written.
fn set_size(node: &mut Value, size: f32) {
    let Some(map) = node.as_object_mut() else {
        return;
    };
    let size = f64::from(size.clamp(0.3, 3.0));
    let size = (size * 100.0).round() / 100.0;
    if size == 1.0 {
        map.remove("size");
    } else {
        map.insert("size".into(), size.into());
    }
}

/// How many times bigger a widget's box gets when its corner moves by `delta`.
fn stretch([_, _, w, h]: Box4, delta: Vec2) -> f32 {
    let by = ((w + delta.x) / w.max(1.0) + (h + delta.y) / h.max(1.0)) / 2.0;
    by.max(0.1)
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
fn pin(layout: &mut Value, rects: &[Box4], placements: &[Placement]) {
    let paths = widget_paths(layout);
    if paths.len() != rects.len() {
        return;
    }
    let left = rects.iter().map(|r| r[0]).fold(f32::MAX, f32::min);
    let top = rects.iter().map(|r| r[1]).fold(f32::MAX, f32::min);
    for (i, (path, r)) in paths.iter().zip(rects).enumerate() {
        let [dx, dy] = placements.get(i).map_or([0.0, 0.0], |p| p.inset);
        if let Some(node) = tree::get_mut(layout, path).and_then(Value::as_object_mut) {
            node.insert(
                "at".into(),
                json!([(r[0] - left + dx).round(), (r[1] - top + dy).round()]),
            );
        }
    }
}

/// After widget `i` changed size, moves the pinned widgets that stood wholly right of it or below it
/// by the same amount, so it doesn't grow over them.
fn follow(layout: &mut Value, old: &[Placement], new: &[Placement], i: usize) {
    if old.len() != new.len() || i >= old.len() || !has_at(layout) {
        return;
    }
    let [x, y, w, h] = old[i].rect;
    let (dw, dh) = (new[i].rect[2] - w, new[i].rect[3] - h);
    if dw == 0.0 && dh == 0.0 {
        return;
    }
    let rects: Vec<Box4> = old
        .iter()
        .enumerate()
        .map(|(j, p)| {
            let [mut px, mut py, pw, ph] = p.rect;
            if j != i {
                if px >= x + w - 0.5 {
                    px += dw;
                }
                if py >= y + h - 0.5 {
                    py += dh;
                }
            }
            [px, py, pw, ph]
        })
        .collect();
    pin(layout, &rects, new);
}

fn has_at(node: &Value) -> bool {
    match tree::children(node) {
        Some(children) => children.iter().any(has_at),
        None => node.get("at").is_some(),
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
                buttons: Vec::new(),
                inset: [0.0, 0.0],
            },
            Placement {
                rect: [0.0, 110.0, 300.0, 150.0],
                parts: keys,
                buttons: Vec::new(),
                inset: [0.0, 0.0],
            },
            Placement {
                rect: [310.0, 140.0, 100.0, 120.0],
                parts: Vec::new(),
                buttons: Vec::new(),
                inset: [0.0, 0.0],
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
    fn a_new_widget_lands_right_of_the_others() {
        let mut state = state();
        let mut profile = json!({ "layout": layout() });
        state.add_widget(&mut profile, "gamepad");
        let added = &profile["layout"]["column"][2];
        assert_eq!(added["widget"], "gamepad");
        let right = placements()
            .iter()
            .map(|p| p.rect[0] + p.rect[2])
            .fold(0.0, f32::max);
        assert_eq!(added["at"], json!([right + GRID, 0.0]));
        assert!(has_at(&profile["layout"]["column"][0]), "others are pinned");
        assert_eq!(state.selected, Some(3));
        state.step(&mut profile, true);
        assert_eq!(profile["layout"], layout());
    }

    #[test]
    fn a_lone_widget_can_get_company_and_the_last_one_can_go() {
        let mut state = state();
        state.placements.truncate(1);
        let mut profile = json!({ "layout": { "widget": "keyboard" } });
        state.add_widget(&mut profile, "mouse");
        assert_eq!(tree::widget_count(&profile["layout"]), 2);

        let mut state = self::state();
        state.placements.truncate(1);
        let mut profile = json!({ "layout": { "widget": "keyboard" } });
        state.remove_widget(&mut profile, 0);
        assert_eq!(profile["layout"], json!({ "column": [] }));
    }

    #[test]
    fn removing_a_widget_leaves_the_rest_in_place() {
        let mut state = state();
        let mut profile = json!({ "layout": layout() });
        state.remove_widget(&mut profile, 0);
        assert_eq!(tree::widget_count(&profile["layout"]), 2);
        assert!(profile["layout"]["column"][0]["row"][0]["at"].is_array());
        assert!(state.in_step(&profile["layout"]));
    }

    #[test]
    fn neighbors_right_and_below_follow_a_size_change() {
        let at = |rect| Placement {
            rect,
            parts: Vec::new(),
            buttons: Vec::new(),
            inset: [0.0, 0.0],
        };
        let old = [
            at([0.0, 0.0, 100.0, 50.0]),
            at([110.0, 0.0, 40.0, 40.0]),
            at([0.0, 60.0, 40.0, 40.0]),
            at([50.0, 20.0, 10.0, 10.0]),
        ];
        let mut new = old.clone();
        new[0].rect = [0.0, 0.0, 130.0, 70.0];
        let widget = |x: f32, y: f32| json!({ "widget": "mouse", "at": [x, y] });
        let mut layout = json!({ "row": [
            widget(0.0, 0.0), widget(110.0, 0.0), widget(0.0, 60.0), widget(50.0, 20.0),
        ]});
        follow(&mut layout, &old, &new, 0);
        assert_eq!(layout["row"][1]["at"], json!([140.0, 0.0]));
        assert_eq!(layout["row"][2]["at"], json!([0.0, 80.0]));
        assert_eq!(
            layout["row"][3]["at"],
            json!([50.0, 20.0]),
            "overlapping stays"
        );

        let mut flow = json!({ "row": [ { "widget": "mouse" }, { "widget": "mouse" } ] });
        let before = flow.clone();
        follow(&mut flow, &old[..2], &new[..2], 0);
        assert_eq!(flow, before, "rows and columns reflow by themselves");
    }

    #[test]
    fn shift_click_collects_keys() {
        let mut s = ArrangeState {
            selected: Some(1),
            keys: true,
            ..state()
        };
        let [x, y, w, h] = s.placements[1].parts[0].1;
        let [wx, wy, _, _] = s.placements[1].rect;
        let at = vec2(wx + x + w / 2.0, wy + y + h / 2.0);
        s.click(at, false);
        let first = s.selected_keys();
        assert_eq!(first.len(), 1);
        s.click(at, true);
        assert!(
            s.picked.is_empty(),
            "a second Shift-click takes it back out"
        );
    }

    #[test]
    fn the_corner_handle_resizes_the_widget() {
        let mut s = ArrangeState {
            selected: Some(0),
            drag: Some(Drag {
                target: Target::Size(0),
                raw: Vec2::ZERO,
                delta: vec2(100.0, 50.0),
                guides: Vec::new(),
                released: false,
                sent: false,
            }),
            ..state()
        };
        let mut profile = json!({ "layout": layout() });
        s.drop(&mut profile);
        assert_eq!(profile["layout"]["column"][0]["size"], json!(1.5));
        s.step(&mut profile, true);
        assert_eq!(profile["layout"], layout(), "one undo step");

        let mut node = json!({ "widget": "mouse", "size": 2.0 });
        set_size(&mut node, 1.0);
        assert_eq!(node, json!({ "widget": "mouse" }));
    }

    #[test]
    fn several_widgets_select_move_and_go_together() {
        let mut s = state();
        s.click(vec2(10.0, 10.0), false);
        s.click(vec2(320.0, 150.0), true);
        assert_eq!(s.selection(), [0, 2]);
        s.click(vec2(320.0, 150.0), true);
        assert_eq!(s.selection(), [0], "a second Shift-click takes it out");

        // A frame over the lower row picks both widgets there and leaves the profile alone.
        let mut profile = json!({ "layout": layout() });
        s.drag = Some(Drag {
            target: Target::Frame(vec2(-5.0, 120.0)),
            raw: vec2(500.0, 200.0),
            delta: Vec2::ZERO,
            guides: Vec::new(),
            released: false,
            sent: false,
        });
        s.drop(&mut profile);
        assert_eq!(s.selection(), [1, 2]);
        assert_eq!(profile["layout"], layout());

        s.remove_selected(&mut profile);
        assert_eq!(tree::widget_count(&profile["layout"]), 1);
        s.step(&mut profile, true);
        assert_eq!(profile["layout"], layout(), "one undo brings both back");
    }

    #[test]
    fn dragging_every_widget_moves_the_overlay_on_screen() {
        for (anchor, expected) in [("bottom-left", [30.0, 0.0]), ("top-right", [10.0, 40.0])] {
            let mut s = ArrangeState {
                selected: Some(0),
                also: vec![1, 2],
                drag: Some(Drag {
                    target: Target::Group(vec![0, 1, 2]),
                    raw: Vec2::ZERO,
                    delta: vec2(10.0, 20.0),
                    guides: Vec::new(),
                    released: false,
                    sent: false,
                }),
                ..state()
            };
            let mut profile = json!({ "anchor": anchor, "offset": [20, 20], "layout": layout() });
            s.drop(&mut profile);
            assert_eq!(profile["offset"], json!(expected), "{anchor}");
            assert_eq!(profile["layout"], layout(), "the widgets keep their places");
            s.step(&mut profile, true);
            assert_eq!(profile["offset"], json!([20.0, 20.0]), "undo");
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
        pin(&mut l, &rects, &[]);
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
    fn keys_can_leave_their_keyboard() {
        let s = ArrangeState {
            selected: Some(1),
            snap: false,
            ..state()
        };
        let (delta, _) = s.snapped(&Target::Keys(vec!["KeyQ".into()]), vec2(-50.0, -50.0), 1.0);
        assert_eq!(delta, vec2(-50.0, -50.0));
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
