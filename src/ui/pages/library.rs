//! Start page: where the overlay shows, and every profile as a card with its overlay drawn.

use crate::lang::t;
use crate::tr;
use std::collections::{HashMap, HashSet};

use egui::{
    Align, Color32, ColorImage, CornerRadius, Layout, Margin, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, vec2,
};

use super::{
    ACCENT, AppUi, BODY, BORDER, CONTROL_HEIGHT, HEADING, ICON, MUTED, Page, R_CARD, S1, S2, S3,
    S4, S5, SMALL, STAGE, TEXT, glyph, group, icon, kbd, live_badge, muted, semibold, setting_row,
    tile, tile_frame,
};
use crate::settings::Display;
use crate::ui::host::{Command, HostView, Outcome, Reply};

const CHOICES: [(Display, &str, &str, &str); 3] = [
    (
        Display::Screen,
        icon::SCREEN,
        "On screen",
        "Over everything, click-through. OBS sees it too.",
    ),
    (
        Display::Obs,
        icon::WINDOW,
        "Only in OBS",
        "Nothing on your screen; the stream shows it.",
    ),
    (
        Display::Hidden,
        icon::HIDDEN,
        "Hidden",
        "Nothing shows; input isn't read.",
    ),
];

const CARD_WIDTH: f32 = 236.0;
const THUMB_HEIGHT: f32 = 132.0;

/// Card thumbnails: each profile drawn once with sample input, again after it's saved.
#[derive(Default)]
pub struct LibraryState {
    thumbs: HashMap<String, TextureHandle>,
    /// Rendered images waiting for upload (results arrive outside the frame).
    pending: Vec<(String, ColorImage)>,
    asked: HashSet<String>,
}

impl LibraryState {
    pub fn on_result(&mut self, name: String, outcome: Outcome) {
        if let Ok(Reply::Image(pixmap)) = outcome {
            self.pending.push((name, trimmed(&pixmap)));
        }
    }

    /// Draw this profile again on the next frame.
    pub fn forget(&mut self, name: &str) {
        self.thumbs.remove(name);
        self.asked.remove(name);
    }

    fn sync(&mut self, ui: &Ui, host: &HostView, commands: &mut Vec<Command>) {
        for (name, image) in self.pending.drain(..) {
            let texture =
                ui.ctx()
                    .load_texture(format!("thumb-{name}"), image, TextureOptions::LINEAR);
            self.thumbs.insert(name, texture);
        }
        self.thumbs.retain(|name, _| host.profiles.contains(name));
        self.asked.retain(|name| host.profiles.contains(name));
        for name in &host.profiles {
            if self.asked.insert(name.clone()) {
                commands.push(Command::Thumbnail(name.clone()));
            }
        }
    }
}

impl AppUi {
    pub(super) fn library(&mut self, ui: &mut Ui, host: &HostView) {
        self.library.sync(ui, host, &mut self.commands);

        ui.label(semibold(t("Where the overlay shows"), HEADING));
        ui.add_space(S2);
        ui.columns(CHOICES.len(), |columns| {
            for (column, (display, code, title, text)) in columns.iter_mut().zip(CHOICES) {
                let selected = host.display == display;
                if choice(column, selected, code, t(title), t(text)) && !selected {
                    self.commands.push(Command::SetDisplay(display));
                }
            }
        });
        if !host.hotkey.is_empty() && host.hotkey_registered {
            ui.add_space(S2);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                kbd(ui, &host.hotkey);
                ui.label(muted(t("hides it and brings it back.")).size(SMALL));
            });
        }
        ui.add_space(S3);
        let mut set_up = false;
        group(ui, "", |ui| set_up = obs_row(ui, host));
        if set_up {
            self.open_obs_setup(host);
        }

        ui.add_space(S5);
        ui.horizontal(|ui| {
            ui.label(semibold(t("Profiles"), HEADING));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(glyph(icon::FOLDER, ICON - 2.0, MUTED)).frame(false))
                    .on_hover_text(t("Open profiles folder"))
                    .clicked()
                {
                    self.commands.push(Command::OpenProfilesFolder);
                }
            });
        });
        ui.add_space(S2);
        let dirty = self.dirty();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S3, S3);
            for name in &host.profiles {
                let active = host.active.as_deref() == Some(name.as_str());
                let unsaved = dirty && self.selected.as_deref() == Some(name.as_str());
                match profile_card(ui, name, self.library.thumbs.get(name), active, unsaved) {
                    Some(CardAction::Open) => {
                        if self.selected.as_deref() != Some(name.as_str()) {
                            self.open(name.clone());
                        }
                        // Picking a profile puts it to use; with unsaved changes elsewhere it
                        // first asks about those, and nothing switches.
                        if !dirty && !active {
                            self.commands.push(Command::Activate(name.clone()));
                        }
                        self.page = Page::Profiles;
                    }
                    Some(CardAction::Show) => self.commands.push(Command::Activate(name.clone())),
                    None => {}
                }
            }
            if new_card(ui) {
                self.start_naming(super::NamingMode::New);
            }
        });
    }
}

/// The OBS setup button; the address, for adding a source by hand, hides behind an icon. True
/// when asked to set up.
fn obs_row(ui: &mut Ui, host: &HostView) -> bool {
    let mut set_up = false;
    let hint = match &host.obs_url {
        Some(_) => t("Inlay adds the scenes to OBS itself."),
        None => t("Another app holds the port; restart Inlay to try again."),
    };
    setting_row(ui, icon::WINDOW, t("Stream with OBS"), Some(hint), |ui| {
        if let Some(url) = &host.obs_url {
            set_up = ui.add(super::primary(t("Set up OBS"))).clicked();
            if ui
                .button(t("Copy address"))
                .on_hover_text(tr!("For a Browser Source added by hand: {}", url))
                .clicked()
            {
                ui.ctx().copy_text(url.clone());
            }
        }
    });
    set_up
}

enum CardAction {
    Open,
    Show,
}

fn profile_card(
    ui: &mut Ui,
    name: &str,
    thumb: Option<&TextureHandle>,
    active: bool,
    unsaved: bool,
) -> Option<CardAction> {
    let mut action = None;
    // The card takes clicks first, so the Show button drawn on top of it still gets its own.
    let (outer, card) = ui.allocate_exact_size(card_size(), Sense::click());
    let card = card
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t("Use and edit this profile"));
    if card.clicked() {
        action = Some(CardAction::Open);
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(outer)
            .layout(Layout::top_down(Align::Min)),
    );
    let drawn = tile_frame(active, card.hovered())
        .inner_margin(Margin::same(S2 as i8))
        .show(&mut child, |ui| {
            ui.set_width(CARD_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (rect, _) = ui.allocate_exact_size(vec2(CARD_WIDTH, THUMB_HEIGHT), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(R_CARD - 4), STAGE);
            match thumb {
                Some(texture) => {
                    let size = texture.size_vec2();
                    let scale = ((rect.width() - S4) / size.x)
                        .min((rect.height() - S4) / size.y)
                        .min(1.0);
                    let image = egui::Rect::from_center_size(rect.center(), size * scale);
                    ui.painter().image(
                        texture.id(),
                        image,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "…",
                        egui::FontId::proportional(BODY),
                        MUTED,
                    );
                }
            }
            ui.add_space(S2);
            ui.horizontal(|ui| {
                ui.set_min_height(CONTROL_HEIGHT);
                ui.spacing_mut().item_spacing.x = S1 + 2.0;
                if unsaved {
                    ui.label(RichText::new("●").size(9.0).color(ACCENT))
                        .on_hover_text(t("unsaved changes"));
                }
                ui.add(
                    egui::Label::new(semibold(name, BODY + 1.0).color(TEXT))
                        .truncate()
                        .selectable(false),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if active {
                        live_badge(ui, t("Live"));
                    } else if ui
                        .button(t("Show"))
                        .on_hover_text(t("Put it on the overlay"))
                        .clicked()
                    {
                        action = Some(CardAction::Show);
                    }
                });
            });
        });
    debug_assert!(
        (drawn.response.rect.size() - outer.size()).length() < 1.0,
        "a card of {} in a slot of {}",
        drawn.response.rect.size(),
        outer.size()
    );
    action
}

fn card_size() -> egui::Vec2 {
    // The margin on every side, the gap above the name and the outline.
    vec2(
        CARD_WIDTH + 2.0 * S2 + 2.0,
        THUMB_HEIGHT + CONTROL_HEIGHT + 3.0 * S2 + 2.0,
    )
}

/// Cut to what's drawn, so a small overlay on a big monitor still fills its card.
fn trimmed(pixmap: &tiny_skia::Pixmap) -> ColorImage {
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    let data = pixmap.data();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if data[(y * w + x) * 4 + 3] > 8 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x0 >= x1 {
        return ColorImage::from_rgba_premultiplied([w, h], data);
    }
    let rows: Vec<u8> = (y0..y1)
        .flat_map(|y| &data[(y * w + x0) * 4..(y * w + x1) * 4])
        .copied()
        .collect();
    ColorImage::from_rgba_premultiplied([x1 - x0, y1 - y0], &rows)
}

/// The last card in the grid; true when clicked.
fn new_card(ui: &mut Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(card_size(), Sense::click());
    let color = if response.hovered() { ACCENT } else { MUTED };
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(R_CARD),
        Stroke::new(1.0, if response.hovered() { ACCENT } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center() - vec2(0.0, 12.0),
        egui::Align2::CENTER_CENTER,
        icon::ADD,
        egui::FontId::new(ICON + 6.0, egui::FontFamily::Name(super::ICONS.into())),
        color,
    );
    ui.painter().text(
        rect.center() + vec2(0.0, 16.0),
        egui::Align2::CENTER_CENTER,
        t("New profile"),
        egui::FontId::proportional(BODY),
        color,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// A display mode tile; true when clicked.
pub(super) fn choice(ui: &mut Ui, selected: bool, code: &str, title: &str, text: &str) -> bool {
    tile(ui, selected, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(94.0);
        // Columns are justified, which would stretch the wrapped text.
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S1);
            ui.horizontal(|ui| {
                ui.label(glyph(
                    code,
                    ICON + 4.0,
                    if selected { ACCENT } else { MUTED },
                ));
                if selected {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(glyph(icon::CHECK, ICON - 2.0, ACCENT));
                    });
                }
            });
            ui.add_space(S1);
            let heading = semibold(title, BODY + 1.0);
            ui.add(
                egui::Label::new(heading.color(if selected { Color32::WHITE } else { TEXT }))
                    .selectable(false),
            );
            ui.add(
                egui::Label::new(RichText::new(text).size(SMALL).color(MUTED)).selectable(false),
            );
        });
    })
}
