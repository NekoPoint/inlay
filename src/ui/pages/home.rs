//! Home page: where the overlay shows and which profile it uses.

use egui::{Align, Color32, Layout, RichText, Ui, vec2};

use super::{
    ACCENT, AppUi, BODY, HEADING, ICON, MUTED, Page, S1, S2, S3, S5, SMALL, TEXT, glyph, group,
    icon, kbd, muted, page_header, semibold, setting_row, tile,
};
use crate::settings::Display;
use crate::ui::host::{Command, HostView};

const CHOICES: [(Display, &str, &str, &str); 3] = [
    (
        Display::Screen,
        icon::SCREEN,
        "On screen",
        "Over everything, and click-through.",
    ),
    (
        Display::Window,
        icon::WINDOW,
        "In a window",
        "On a solid color, to capture in OBS.",
    ),
    (
        Display::Hidden,
        icon::HIDDEN,
        "Hidden",
        "Nothing shows; input isn't read.",
    ),
];

impl AppUi {
    pub(super) fn home(&mut self, ui: &mut Ui, host: &HostView) {
        page_header(ui, "Home", |_| {});
        ui.label(semibold("Overlay", HEADING));
        ui.add_space(S1);
        ui.columns(CHOICES.len(), |columns| {
            for (column, (display, code, title, text)) in columns.iter_mut().zip(CHOICES) {
                let selected = host.display == display;
                if choice(column, selected, code, title, text) && !selected {
                    self.commands.push(Command::SetDisplay(display));
                }
            }
        });
        if !host.hotkey.is_empty() && host.hotkey_registered {
            ui.add_space(S2);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                kbd(ui, &host.hotkey);
                ui.label(muted("hides it and brings it back.").size(SMALL));
            });
        }
        if host.display == Display::Window {
            ui.add_space(S3);
            group(ui, "", |ui| {
                self.background_row(
                    ui,
                    host,
                    "In OBS: Window Capture of \"Inlay — Window\", then a Color Key filter with this color.",
                );
            });
        }
        ui.add_space(S5);
        group(ui, "Profile", |ui| {
            let dirty = self.dirty();
            let hint = dirty.then(|| {
                format!(
                    "\"{}\" has unsaved changes; save or discard them to switch.",
                    self.selected.as_deref().unwrap_or_default()
                )
            });
            setting_row(
                ui,
                icon::PROFILES,
                "On the overlay",
                hint.as_deref(),
                |ui| {
                    if ui.button("Edit profiles").clicked() {
                        self.page = Page::Profiles;
                    }
                    let active = host.active.as_deref().unwrap_or("Built-in default");
                    ui.add_enabled_ui(!dirty, |ui| {
                        super::combo("active_profile")
                            .selected_text(active)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for name in &host.profiles {
                                    let on = host.active.as_deref() == Some(name.as_str());
                                    if ui.selectable_label(on, name).clicked() && !on {
                                        self.commands.push(Command::Activate(name.clone()));
                                    }
                                }
                            });
                    });
                },
            );
        });
        ui.add_space(S5);
        group(ui, "", |ui| {
            setting_row(
                ui,
                icon::POWER,
                "Quit Inlay",
                Some("Closing this window leaves the overlay running."),
                |ui| {
                    if ui.button("Quit").clicked() {
                        self.request_quit();
                    }
                },
            );
        });
    }
}

/// A display mode tile; true when clicked.
fn choice(ui: &mut Ui, selected: bool, code: &str, title: &str, text: &str) -> bool {
    tile(ui, selected, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(92.0);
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
