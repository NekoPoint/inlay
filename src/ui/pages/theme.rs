//! The design system: color roles, type, spacing and the parts every page is built from.
//! Values mirror DESIGN.md; change both together.

use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, TextStyle, Theme, Ui, Widget, vec2,
};

pub const SEMIBOLD: &str = "semibold";
pub const ICONS: &str = "icons";

// Surfaces, darkest to lightest.
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0d, 0x0e, 0x10);
pub const BG: Color32 = Color32::from_rgb(0x12, 0x13, 0x15);
pub const PANEL: Color32 = Color32::from_rgb(0x18, 0x19, 0x1c);
pub const PANEL_2: Color32 = Color32::from_rgb(0x20, 0x22, 0x26);
pub const HOVER: Color32 = Color32::from_rgb(0x28, 0x2a, 0x2f);
pub const STAGE: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0c);
pub const BORDER: Color32 = Color32::from_rgb(0x27, 0x29, 0x2e);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x37, 0x3a, 0x40);
// Text.
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe9, 0xec);
pub const MUTED: Color32 = Color32::from_rgb(0x8f, 0x93, 0x9b);
pub const FAINT: Color32 = Color32::from_rgb(0x63, 0x67, 0x6f);
// Signals: brass is what you act on or picked, green is what is live on the overlay.
pub const ACCENT: Color32 = Color32::from_rgb(0xe2, 0xb0, 0x4a);
/// Text and marks drawn on an ACCENT fill.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1a, 0x14, 0x08);
pub const GREEN: Color32 = Color32::from_rgb(0x2d, 0xa0, 0x26);
pub const GREEN_LIGHT: Color32 = Color32::from_rgb(0x7f, 0xd3, 0x5e);
pub const DANGER: Color32 = Color32::from_rgb(0xf2, 0x6d, 0x6d);

// Type scale.
pub const TITLE: f32 = 22.0;
pub const HEADING: f32 = 15.0;
pub const BODY: f32 = 14.0;
pub const SMALL: f32 = 12.0;
pub const ICON: f32 = 16.0;

// Spacing scale.
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 24.0;
pub const S6: f32 = 32.0;

// Radii.
pub const R_SMALL: u8 = 4;
pub const R_CONTROL: u8 = 6;
pub const R_CARD: u8 = 10;

pub const CONTROL_HEIGHT: f32 = 30.0;
pub const ROW_HEIGHT: f32 = 52.0;

/// Segoe Fluent Icons code points.
pub mod icon {
    pub const BACK: &str = "\u{E72B}";
    pub const PROFILES: &str = "\u{E8F1}";
    pub const STYLES: &str = "\u{E790}";
    pub const CURSOR: &str = "\u{E962}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ABOUT: &str = "\u{E946}";
    pub const LANGUAGE: &str = "\u{E774}";
    pub const KEYBOARD: &str = "\u{E765}";
    pub const SCREEN: &str = "\u{E7F4}";
    pub const WINDOW: &str = "\u{E737}";
    pub const HIDDEN: &str = "\u{ED1A}";
    pub const CHECK: &str = "\u{E73E}";
    pub const ADD: &str = "\u{E710}";
    pub const FOLDER: &str = "\u{E838}";
    pub const COPY: &str = "\u{E8C8}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const DELETE: &str = "\u{E74D}";
    pub const CODE: &str = "\u{E943}";
    pub const RESET: &str = "\u{E72C}";
    pub const CHEVRON: &str = "\u{E76C}";
    pub const POWER: &str = "\u{E7E8}";
    pub const CAMERA: &str = "\u{E722}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const NEWS: &str = "\u{E789}";
    pub const START: &str = "\u{E768}";
    pub const CLOSE: &str = "\u{E711}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const REDO: &str = "\u{E7A6}";
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, BORDER_STRONG);
        v.window_corner_radius = CornerRadius::same(R_CARD);
        v.menu_corner_radius = CornerRadius::same(R_CARD);
        v.extreme_bg_color = Color32::from_rgb(0x0e, 0x0f, 0x11);
        v.faint_bg_color = PANEL_2;
        v.code_bg_color = PANEL_2;
        v.hyperlink_color = ACCENT;
        v.error_fg_color = DANGER;
        v.warn_fg_color = Color32::from_rgb(0xf0, 0xb4, 0x5a);
        v.override_text_color = Some(TEXT);
        // Picked segments stay neutral; brass is kept for focus and the main action.
        v.selection.bg_fill = BORDER_STRONG;
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.window_shadow.color = Color32::from_black_alpha(120);
        v.popup_shadow.color = Color32::from_black_alpha(100);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(R_CONTROL);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
        v.widgets.inactive.weak_bg_fill = PANEL_2;
        v.widgets.inactive.bg_fill = PANEL_2;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x48, 0x4c, 0x54));
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
        v.widgets.active.weak_bg_fill = PANEL_2;
        v.widgets.active.bg_fill = PANEL_2;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.fg_stroke = Stroke::new(1.5, TEXT);
        v.widgets.open.weak_bg_fill = HOVER;
        v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_STRONG);

        let s = &mut style.spacing;
        s.item_spacing = vec2(S2, S2);
        s.button_padding = vec2(S3, 5.0);
        s.interact_size.y = CONTROL_HEIGHT;
        s.slider_width = 220.0;
        s.combo_width = 180.0;
        s.icon_width = 16.0;
        s.icon_spacing = S2;
        s.menu_margin = Margin::same(6);
        s.window_margin = Margin::same(20);

        style.text_styles = [
            (TextStyle::Heading, FontId::new(TITLE, semibold_family())),
            (TextStyle::Body, FontId::proportional(BODY)),
            (TextStyle::Button, FontId::proportional(BODY)),
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

pub fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(semibold_family()).size(size)
}

pub fn glyph(code: &str, size: f32, color: Color32) -> RichText {
    RichText::new(code)
        .family(FontFamily::Name(ICONS.into()))
        .size(size)
        .color(color)
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

/// A page's title, with its actions on the right.
pub fn page_header(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(CONTROL_HEIGHT);
        ui.label(semibold(title, TITLE));
        ui.with_layout(Layout::right_to_left(Align::Center), actions);
    });
    ui.add_space(S5 - S2);
}

/// A titled surface; groups one subject.
pub fn card<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(R_CARD)
        .inner_margin(Margin::same(S4 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(semibold(title, HEADING));
                ui.add_space(S1);
            }
            add(ui)
        })
        .inner
}

/// A card of setting rows, separated by hairlines; the title sits above it.
pub fn group<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !title.is_empty() {
        ui.label(semibold(title, HEADING));
        ui.add_space(S1);
    }
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(R_CARD)
        .inner_margin(Margin::symmetric(S4 as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

/// One setting: icon, label and an optional fact under it on the left, the control on the right.
/// Rows after the first in a group get a hairline above.
pub fn setting_row<R>(
    ui: &mut Ui,
    glyph_code: &str,
    label: &str,
    hint: Option<&str>,
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    if ui.min_rect().height() > 1.0 {
        hairline(ui);
    }
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_HEIGHT);
        ui.spacing_mut().item_spacing = vec2(S3, 2.0);
        ui.label(glyph(glyph_code, ICON, MUTED));
        ui.vertical(|ui| {
            ui.add_space(if hint.is_some() { 9.0 } else { 17.0 });
            ui.label(RichText::new(label).size(BODY));
            if let Some(hint) = hint {
                ui.label(muted(hint).size(SMALL));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            control(ui)
        })
        .inner
    })
    .inner
}

pub fn hairline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, BORDER));
}

/// The one main action of a region.
pub fn primary(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(semibold(text, BODY).color(ON_ACCENT))
        .fill(ACCENT)
        .stroke(Stroke::NONE)
        .min_size(vec2(0.0, CONTROL_HEIGHT))
}

/// A small icon-only button that shows its frame on hover; name it with `on_hover_text`.
pub fn tool_button(code: &str, color: Color32) -> egui::Button<'static> {
    egui::Button::new(glyph(code, ICON - 4.0, color))
        .frame_when_inactive(false)
        .min_size(vec2(24.0, 24.0))
}

/// A button with a leading icon.
pub fn icon_button(code: &str, text: &str) -> egui::Button<'static> {
    egui::Button::new(format!("{code}  {text}")).min_size(vec2(0.0, CONTROL_HEIGHT))
}

/// Something live, such as the profile on the overlay.
pub fn live_badge(ui: &mut Ui, text: &str) -> Response {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), FontId::proportional(SMALL), GREEN_LIGHT);
    // Takes a control's height so it lines up with the buttons beside it.
    let dot = 6.0;
    let width = S2 + dot + 6.0 + galley.size().x + S2;
    let (slot, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    let rect = egui::Rect::from_center_size(slot.center(), vec2(width, 24.0));
    let painter = ui.painter();
    painter.rect_filled(rect, R_CARD, GREEN.gamma_multiply(0.16));
    let left = rect.left_center() + vec2(S2, 0.0);
    painter.circle_filled(left + vec2(dot / 2.0, 0.0), dot / 2.0, GREEN_LIGHT);
    let at = left + vec2(dot + 6.0, -galley.size().y / 2.0);
    painter.galley(at, galley, GREEN_LIGHT);
    response
}

pub fn kbd(ui: &mut Ui, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::monospace(SMALL + 1.0), TEXT);
    // Takes a control's height so it lines up with the buttons beside it.
    let (slot, _) =
        ui.allocate_exact_size(vec2(galley.size().x + 14.0, CONTROL_HEIGHT), Sense::hover());
    let rect = egui::Rect::from_center_size(slot.center(), vec2(slot.width(), 24.0));
    let painter = ui.painter();
    painter.rect(
        rect,
        R_SMALL,
        PANEL_2,
        Stroke::new(1.0, BORDER_STRONG),
        StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, TEXT);
}

/// A Fluent chevron for drop-downs, in place of egui's filled triangle.
pub fn combo(id: impl egui::AsIdSalt) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id).icon(|ui, rect, visuals, open| {
        let c = rect.center();
        let (w, h) = (4.0, if open { -2.0 } else { 2.0 });
        ui.painter().line(
            vec![c + vec2(-w, -h), c + vec2(0.0, h), c + vec2(w, -h)],
            Stroke::new(1.25, visuals.fg_stroke.color),
        );
    })
}

/// An on/off switch, for settings that apply at once.
pub fn toggle(on: &mut bool) -> impl Widget + '_ {
    move |ui: &mut Ui| {
        let size = vec2(40.0, 20.0);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, "")
        });
        if ui.is_rect_visible(rect) {
            let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
            let hovered = response.hovered();
            let off_fill = if hovered { HOVER } else { PANEL_2 };
            let fill = lerp_color(off_fill, ACCENT, t);
            let stroke = if *on {
                Stroke::NONE
            } else {
                Stroke::new(1.0, if hovered { MUTED } else { FAINT })
            };
            let radius = rect.height() / 2.0;
            let painter = ui.painter();
            painter.rect(rect, radius, fill, stroke, StrokeKind::Inside);
            let knob = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
            let knob_radius = if response.is_pointer_button_down_on() {
                7.0
            } else {
                6.0
            };
            let knob_color = lerp_color(MUTED, ON_ACCENT, t);
            painter.circle_filled(egui::pos2(knob, rect.center().y), knob_radius, knob_color);
            if response.has_focus() {
                painter.rect_stroke(
                    rect.expand(2.0),
                    radius + 2.0,
                    Stroke::new(1.0, ACCENT),
                    StrokeKind::Outside,
                );
            }
        }
        response
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// A clickable surface: hover lightens it, selection outlines it in the accent.
pub fn tile_frame(selected: bool, hovered: bool) -> Frame {
    let (fill, stroke) = match (selected, hovered) {
        (true, _) => (ACCENT.gamma_multiply(0.06), Stroke::new(1.0, ACCENT)),
        (false, true) => (PANEL_2, Stroke::new(1.0, BORDER_STRONG)),
        (false, false) => (PANEL, Stroke::new(1.0, BORDER)),
    };
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(R_CARD)
        .inner_margin(Margin::same(S3 as i8))
}

/// Draws `add` in a tile that answers hover and click; true when clicked.
pub fn tile(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui)) -> bool {
    let mut prepared = tile_frame(selected, false).begin(ui);
    add(&mut prepared.content_ui);
    let hovered = ui.rect_contains_pointer(prepared.content_ui.min_rect().expand(S3));
    prepared.frame = tile_frame(selected, hovered && ui.is_enabled());
    let response = prepared
        .end(ui)
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.clicked()
}

/// Tabs over one region; true when the choice changed.
pub fn segmented(ui: &mut Ui, index: &mut usize, labels: &[&str]) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(SIDEBAR)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(R_CONTROL + 2)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, label) in labels.iter().enumerate() {
                    let on = *index == i;
                    let text = if on {
                        semibold(*label, BODY)
                    } else {
                        RichText::new(*label).size(BODY).color(MUTED)
                    };
                    let button = egui::Button::new(text)
                        .fill(if on { PANEL_2 } else { Color32::TRANSPARENT })
                        .stroke(if on {
                            Stroke::new(1.0, BORDER_STRONG)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(R_CONTROL)
                        .min_size(vec2(120.0, CONTROL_HEIGHT - 4.0));
                    if ui.add(button).clicked() && !on {
                        *index = i;
                        changed = true;
                    }
                }
            });
        });
    changed
}
