//! Profiles page: the list, the form, previews, the save bar and the name prompt.

use std::time::{Duration, Instant};

use egui::{Align, Frame, Id, Layout, Margin, RichText, Stroke, Ui, vec2};
use serde_json::Value;

use super::{
    ACCENT, AppUi, BG, BORDER, CONTROL_HEIGHT, Confirm, DANGER, GREEN_LIGHT, HEADING, ICON, MUTED,
    PANEL, S2, S3, S4, S5, TEXT, TITLE, Then, card, glyph, icon, icon_button, layout, live_badge,
    muted, placement, primary, segmented, semibold, toggle,
};
use crate::ui::host::{Command, HostView, Outcome, name_problem};

/// The form needs this much width; the screen preview only shows if it leaves that much.
const FORM_MIN_WIDTH: f32 = 540.0;
const LIST_WIDTH: f32 = 220.0;
const SCREEN_DEFAULT_WIDTH: f32 = 340.0;
const SCREEN_MIN_WIDTH: f32 = 300.0;

/// Edits settle this long before they go to the real overlay.
const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NamingMode {
    New,
    Duplicate,
    Rename,
}

pub(super) struct Naming {
    pub(super) mode: NamingMode,
    pub(super) text: String,
    pub(super) error: Option<String>,
    pub(super) focus: bool,
}

impl AppUi {
    pub(super) fn profiles_page(&mut self, ui: &mut Ui, host: &HostView) {
        if self.profile.is_some() {
            let dirty = self.dirty();
            egui::Panel::bottom("savebar")
                .frame(
                    Frame::new()
                        .fill(if dirty {
                            ACCENT.gamma_multiply(0.10)
                        } else {
                            PANEL
                        })
                        .stroke(Stroke::new(1.0, if dirty { ACCENT } else { BORDER }))
                        .inner_margin(Margin::symmetric(S4 as i8, S2 as i8)),
                )
                .show(ui, |ui| self.save_bar(ui, host));
        }

        egui::Panel::left("side")
            .resizable(false)
            .exact_size(LIST_WIDTH)
            .frame(
                Frame::new()
                    .fill(BG)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::symmetric(S2 as i8, S5 as i8)),
            )
            .show(ui, |ui| self.profile_list(ui, host));

        let room = ui.available_width();
        if let Some(profile) = &self.profile
            && room >= FORM_MIN_WIDTH + SCREEN_DEFAULT_WIDTH
        {
            egui::Panel::right("screen")
                .resizable(true)
                .default_size(SCREEN_DEFAULT_WIDTH)
                .min_size(SCREEN_MIN_WIDTH)
                .max_size(room - FORM_MIN_WIDTH)
                .frame(
                    Frame::new()
                        .fill(BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .inner_margin(Margin::symmetric(S4 as i8, S5 as i8)),
                )
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if let Some(cmd) = self.screen.show(ui, profile, &self.forms, host) {
                            self.commands.push(cmd);
                        }
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::symmetric(S5 as i8, S5 as i8))
                            .show(ui, |ui| self.main(ui, host));
                    });
            });
    }

    pub(super) fn profile_list(&mut self, ui: &mut Ui, host: &HostView) {
        ui.horizontal(|ui| {
            ui.add_space(S2);
            ui.label(semibold("Profiles", HEADING));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(glyph(icon::FOLDER, ICON - 2.0, MUTED)).frame(false))
                    .on_hover_text("Open profiles folder")
                    .clicked()
                {
                    self.commands.push(Command::OpenProfilesFolder);
                }
                if ui
                    .add(egui::Button::new(glyph(icon::ADD, ICON - 2.0, MUTED)).frame(false))
                    .on_hover_text("New profile")
                    .clicked()
                {
                    self.start_naming(NamingMode::New);
                }
            });
        });
        ui.add_space(S3);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if host.profiles.is_empty() {
                ui.label(muted("No profiles yet."));
            }
            let dirty = self.dirty();
            for name in &host.profiles {
                let selected = self.selected.as_deref() == Some(name.as_str());
                let active = host.active.as_deref() == Some(name.as_str());
                let mark = if selected && dirty {
                    Some((ACCENT, "unsaved changes"))
                } else if active {
                    Some((GREEN_LIGHT, "on the overlay"))
                } else {
                    None
                };
                let code = if active { icon::SCREEN } else { icon::DOCUMENT };
                let row = super::nav_item(ui, selected, code, name, mark).on_hover_text(name);
                if row.clicked() && !selected {
                    self.open(name.clone());
                }
            }
        });
    }

    pub(super) fn main(&mut self, ui: &mut Ui, host: &HostView) {
        ui.set_max_width(ui.available_width().min(900.0));
        if let Some(name) = self.selected.clone() {
            self.title_bar(ui, host, &name);
            ui.add_space(S4);
        } else {
            card(ui, "", |ui| {
                ui.label(muted("Pick a profile on the left, or create one."));
                ui.add_space(S2);
                if ui.add(primary("New profile")).clicked() {
                    self.start_naming(NamingMode::New);
                }
            });
        }

        match &mut self.profile {
            Some(profile) => {
                let mut mode = self.arrange.open as usize;
                if segmented(ui, &mut mode, &["Options", "Arrange"]) {
                    self.arrange.open = mode == 1;
                }
                ui.add_space(S3);
                if self.arrange.open {
                    if let Some(command) = self.arrange.show(ui, profile) {
                        self.commands.push(command);
                    }
                } else {
                    placement::show(ui, profile, &self.forms, host);
                    ui.add_space(S4);
                    self.layout.show(ui, profile, &self.forms);
                }
                ui.add_space(S5);
            }
            None => match (&self.selected, &self.error) {
                (Some(_), Some(error)) => {
                    card(ui, "", |ui| {
                        ui.label(
                            RichText::new(format!("● {error}"))
                                .color(DANGER)
                                .monospace(),
                        );
                        ui.label(muted(
                            "Fix the file in the profiles folder, then pick the profile again.",
                        ));
                    });
                }
                (Some(_), None) => {
                    ui.label(muted("Loading…"));
                }
                _ => {}
            },
        }
    }

    pub(super) fn title_bar(&mut self, ui: &mut Ui, host: &HostView, name: &str) {
        let dirty = self.dirty();
        let active = host.active.as_deref() == Some(name);
        ui.horizontal(|ui| {
            ui.set_min_height(CONTROL_HEIGHT);
            // Narrow windows keep only the icons, and long names give way to the buttons.
            let compact = ui.available_width() < 680.0;
            let name_width = (ui.available_width() - if compact { 260.0 } else { 460.0 }).max(80.0);
            ui.scope(|ui| {
                ui.set_max_width(name_width);
                ui.add(egui::Label::new(semibold(name, TITLE)).truncate());
            });
            if active {
                live_badge(ui, "On the overlay");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let delete = ui
                    .add_enabled(
                        !dirty && !active,
                        egui::Button::new(glyph(icon::DELETE, ICON - 2.0, DANGER))
                            .min_size(vec2(CONTROL_HEIGHT, CONTROL_HEIGHT)),
                    )
                    .on_hover_text("Delete")
                    .on_disabled_hover_text(if active {
                        "Show another profile on the overlay first"
                    } else {
                        "Save or discard first"
                    });
                if delete.clicked() {
                    self.confirm = Some(Confirm::Delete(name.to_owned()));
                }
                if action(ui, !dirty, compact, icon::RENAME, "Rename")
                    .on_disabled_hover_text("Save or discard first")
                    .clicked()
                {
                    self.start_naming(NamingMode::Rename);
                }
                if action(ui, !dirty, compact, icon::COPY, "Duplicate")
                    .on_disabled_hover_text("Save or discard first")
                    .clicked()
                {
                    self.start_naming(NamingMode::Duplicate);
                }
                if !active
                    && action(ui, !dirty, compact, icon::SCREEN, "Show on overlay")
                        .on_disabled_hover_text("Save first")
                        .clicked()
                {
                    self.commands.push(Command::Activate(name.to_owned()));
                }
            });
        });
    }

    /// Name prompt for New / Duplicate / Rename, as a dialog so it's never scrolled out of view.
    pub(super) fn name_dialog(&mut self, ctx: &egui::Context, host: &HostView) {
        let selected = self.selected.clone().unwrap_or_default();
        let Some(naming) = &mut self.naming else {
            return;
        };
        let (title, action) = match naming.mode {
            NamingMode::New => ("New profile".to_owned(), "Create"),
            NamingMode::Duplicate => (format!("Duplicate \"{selected}\" as"), "Duplicate"),
            NamingMode::Rename => (format!("Rename \"{selected}\" to"), "Rename"),
        };
        let current = (naming.mode == NamingMode::Rename).then_some(selected.as_str());
        let name = naming.text.as_str();
        let problem = name_problem(name).map(str::to_owned).or_else(|| {
            if Some(name) == current {
                return Some("That is the current name.".into());
            }
            let lower = name.to_lowercase();
            host.profiles
                .iter()
                .any(|t| {
                    t.to_lowercase() == lower
                        && Some(t.to_lowercase()) != current.map(str::to_lowercase)
                })
                .then(|| "A profile with that name already exists.".into())
        });

        let mut submit = false;
        let mut cancel = false;
        let modal = egui::Modal::new(Id::unique("name")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(semibold(&title, HEADING + 1.0));
            ui.add_space(S3);
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut naming.text)
                        .char_limit(64)
                        .desired_width(260.0)
                        .min_size(vec2(0.0, CONTROL_HEIGHT))
                        .align(egui::Align2::LEFT_CENTER),
                );
                if naming.focus {
                    naming.focus = false;
                    edit.request_focus();
                }
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
                submit |= enter && problem.is_none();
                submit |= ui.add_enabled(problem.is_none(), primary(action)).clicked();
                cancel |= ui
                    .add(egui::Button::new("Cancel").min_size(vec2(0.0, CONTROL_HEIGHT)))
                    .clicked();
            });
            if let Some(error) = &naming.error {
                ui.label(RichText::new(format!("● {error}")).color(DANGER));
            } else if let Some(problem) = &problem
                && !naming.text.is_empty()
            {
                ui.label(muted(problem.as_str()));
            }
        });
        cancel |= modal.should_close() && !submit;

        if cancel {
            self.naming = None;
        } else if submit {
            let to = naming.text.clone();
            naming.error = None;
            self.commands.push(match naming.mode {
                NamingMode::New => Command::Create(to),
                NamingMode::Duplicate => Command::Duplicate { from: selected, to },
                NamingMode::Rename => Command::Rename { from: selected, to },
            });
        }
    }

    pub(super) fn save_bar(&mut self, ui: &mut Ui, host: &HostView) {
        let dirty = self.dirty();
        ui.horizontal(|ui| {
            let status = if let Some(error) = &self.error {
                RichText::new(format!("● {error}")).color(DANGER)
            } else if dirty {
                let mut text = "Unsaved changes".to_owned();
                if self.on_screen && host.previewing {
                    text.push_str(" — previewing on the overlay");
                }
                RichText::new(text).color(TEXT)
            } else if let Some(notice) = &self.notice {
                RichText::new(format!("● {notice}")).color(GREEN_LIGHT)
            } else {
                muted("All changes saved")
            };
            ui.add(egui::Label::new(status).truncate());
            if dirty && let Some(e) = &self.preview_error {
                ui.label(RichText::new(format!("· preview: {e}")).color(DANGER))
                    .on_hover_text(e);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(dirty, primary("Save"))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                {
                    self.save();
                }
                if ui
                    .add_enabled(
                        dirty,
                        egui::Button::new("Discard").min_size(vec2(0.0, CONTROL_HEIGHT)),
                    )
                    .clicked()
                {
                    self.discard();
                }
                ui.add_space(S3);
                ui.add(toggle(&mut self.on_screen))
                    .on_hover_text("Show unsaved changes on the real overlay while you edit");
                ui.label("Preview on screen");
            });
        });
    }

    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let save = ctx.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::S,
            ))
        });
        if save && self.dirty() && self.confirm.is_none() {
            self.save();
        }
    }

    /// Notes when the working copy last changed, for the debounced previews.
    pub(super) fn track_edits(&mut self) {
        if self.profile != self.last_seen {
            self.last_seen = self.profile.clone();
            self.edited_at = Instant::now();
            if self.profile.is_some() && self.dirty() {
                self.notice = None;
            }
        }
    }

    /// Sends unsaved changes to the real overlay once edits settle; ends the preview when they're gone.
    pub(super) fn sync_preview(&mut self, ctx: &egui::Context) {
        // A save queued this frame ends any preview itself.
        if self
            .commands
            .iter()
            .any(|c| matches!(c, Command::Save { .. }))
        {
            return;
        }
        let want = (self.on_screen && self.dirty())
            .then(|| self.profile.clone())
            .flatten();
        if want == self.previewed {
            return;
        }
        match want {
            None => {
                self.commands.push(Command::EndPreview);
                self.previewed = None;
                self.preview_error = None;
            }
            Some(profile) => {
                let waited = self.edited_at.elapsed();
                if waited >= PREVIEW_DEBOUNCE {
                    self.commands.push(Command::Preview(profile.clone()));
                    self.previewed = Some(profile);
                } else {
                    ctx.request_repaint_after(PREVIEW_DEBOUNCE - waited);
                }
            }
        }
    }

    pub(super) fn open(&mut self, name: String) {
        if self.dirty() {
            self.confirm = Some(Confirm::Discard(Then::Open(name)));
        } else {
            self.load(name);
        }
    }

    pub(super) fn start_naming(&mut self, mode: NamingMode) {
        if mode == NamingMode::New && self.dirty() {
            self.confirm = Some(Confirm::Discard(Then::Name(mode)));
            return;
        }
        let selected = self.selected.clone().unwrap_or_default();
        self.naming = Some(Naming {
            mode,
            text: match mode {
                NamingMode::New => String::new(),
                NamingMode::Duplicate => format!("{selected} copy"),
                NamingMode::Rename => selected,
            },
            error: None,
            focus: true,
        });
    }

    pub(super) fn load(&mut self, name: String) {
        self.selected = Some(name.clone());
        self.profile = None;
        self.saved = Value::Null;
        self.error = None;
        self.notice = None;
        self.preview_error = None;
        self.layout = layout::LayoutState::default();
        self.arrange.reset();
        self.commands.push(Command::Open(name));
    }

    pub(super) fn save(&mut self) {
        if let (Some(name), Some(profile)) = (&self.selected, &self.profile) {
            self.error = None;
            self.commands.push(Command::Save {
                name: name.clone(),
                profile: profile.clone(),
            });
        }
    }

    pub(super) fn discard(&mut self) {
        if self.profile.is_some() {
            self.profile = Some(self.saved.clone());
            self.error = None;
            self.notice = Some("Changes discarded.".into());
        }
    }

    pub(super) fn named(&mut self, to: String, result: Outcome, verb: &str) {
        match result {
            Ok(_) => {
                self.naming = None;
                self.load(to.clone());
                self.notice = Some(format!("{verb} \"{to}\"."));
            }
            Err(e) => match &mut self.naming {
                Some(naming) => naming.error = Some(e),
                None => self.error = Some(e),
            },
        }
    }
}

/// A header button; icon only, with the text as a tooltip, when `compact`.
fn action(ui: &mut Ui, enabled: bool, compact: bool, code: &str, text: &str) -> egui::Response {
    if compact {
        let button = egui::Button::new(glyph(code, ICON - 2.0, TEXT))
            .min_size(vec2(CONTROL_HEIGHT, CONTROL_HEIGHT));
        ui.add_enabled(enabled, button).on_hover_text(text)
    } else {
        ui.add_enabled(enabled, icon_button(code, text))
    }
}
