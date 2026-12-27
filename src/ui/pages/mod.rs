//! App window contents: `AppUi`, the top bar and what ties the pages together.

mod about;
mod arrange;
mod cursor_page;
mod fields;
mod games;
mod gradient;
mod keys;
mod library;
mod my_styles;
mod obs_setup;
mod placement;
mod preview;
mod pro;
mod profiles;
mod screen_view;
mod settings;
#[cfg(test)]
mod shots;
mod studio;
mod styles;
#[cfg(test)]
mod tests;
mod theme;

use crate::lang::t;
use crate::tr;
use std::time::Instant;

use egui::{Align, Frame, Id, Layout, Margin, Response, RichText, Sense, Stroke, Ui, vec2};
use serde_json::Value;

use super::host::{Command, HostView, Outcome, Reply};
use super::schema::Forms;
use crate::settings::Display;
use profiles::{Naming, NamingMode};
pub use theme::*;

const PAGE_WIDTH: f32 = 860.0;
const STYLES_WIDTH: f32 = 1280.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Profiles,
    Styles,
    Cursor,
    Settings,
    About,
}

enum Confirm {
    /// Unsaved changes; then open this profile (or start a name prompt).
    Discard(Then),
    Delete(String),
    /// The window's close button with unsaved changes.
    Close,
}

enum Then {
    Open(String),
    Name(NamingMode),
}

pub struct AppUi {
    page: Page,
    /// A setting the overlay or Windows refused; shown on Home and Settings.
    page_error: Option<String>,
    forms: Forms,
    /// `host.language` as of the last frame: the forms hold texts in it.
    language: String,
    started: bool,
    selected: Option<String>,
    /// Working copy being edited.
    profile: Option<Value>,
    /// Last saved (or opened) version, to tell unsaved changes.
    saved: Value,
    error: Option<String>,
    notice: Option<String>,
    naming: Option<Naming>,
    confirm: Option<Confirm>,
    /// Pick the active (or first) profile on the next frame.
    reopen: bool,
    /// Show unsaved changes on the real overlay.
    on_screen: bool,
    /// Last sent on-screen preview (`None` = the saved profile is shown).
    previewed: Option<Value>,
    preview_error: Option<String>,
    /// Profile as of the last frame, and when it last changed.
    last_seen: Option<Value>,
    edited_at: Instant,
    shortcut_made: bool,
    obs: Option<obs_setup::ObsSetup>,
    cursor_try: cursor_page::TryField,
    /// Name box of the Cursor page's "Save preset".
    cursor_name: String,
    /// The screen being edited; `None` = the profile's main one.
    screen_edit: Option<usize>,
    /// Answer of the last update check: a newer version, `None` inside for "up to date".
    update: Option<Result<Option<String>, String>>,
    games: games::GamesState,
    arrange: arrange::ArrangeState,
    /// Profile editor tab: Widgets, Arrange or Placement.
    tab: usize,
    styles: styles::StylesState,
    hotkey: settings::HotkeyState,
    library: library::LibraryState,
    about: about::AboutState,
    screen: preview::PreviewState,
    commands: Vec<Command>,
    /// Close after the pending save succeeds.
    close_after_save: bool,
    close: bool,
    /// Closing quits the whole app, not just this window.
    quit: bool,
}

impl AppUi {
    pub fn new() -> Self {
        Self {
            page: Page::Home,
            page_error: None,
            forms: Forms::build(),
            language: "en".into(),
            started: false,
            selected: None,
            profile: None,
            saved: Value::Null,
            error: None,
            notice: None,
            naming: None,
            confirm: None,
            reopen: false,
            on_screen: true,
            previewed: None,
            preview_error: None,
            last_seen: None,
            edited_at: Instant::now(),
            shortcut_made: false,
            obs: None,
            cursor_try: Default::default(),
            cursor_name: String::new(),
            screen_edit: None,
            update: None,
            games: Default::default(),
            arrange: arrange::ArrangeState::default(),
            tab: 0,
            styles: styles::StylesState::default(),
            hotkey: settings::HotkeyState::default(),
            library: library::LibraryState::default(),
            about: about::AboutState::default(),
            screen: preview::PreviewState::default(),
            commands: Vec::new(),
            close_after_save: false,
            close: false,
            quit: false,
        }
    }

    fn dirty(&self) -> bool {
        self.profile.as_ref().is_some_and(|p| *p != self.saved)
    }

    /// The window's close button: true to close now; with unsaved changes, asks first.
    pub fn request_close(&mut self) -> bool {
        if self.dirty() {
            self.confirm = Some(Confirm::Close);
            false
        } else {
            true
        }
    }

    /// Quit Inlay; with unsaved changes, asks first.
    pub fn request_quit(&mut self) {
        self.quit = true;
        if self.request_close() {
            self.close = true;
        }
    }

    pub fn quitting(&self) -> bool {
        self.quit
    }

    /// True once the user chose to close (after a save or discard).
    pub fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.close)
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    pub fn show(&mut self, ui: &mut Ui, host: &HostView) {
        if self.language != host.language {
            self.language.clone_from(&host.language);
            crate::lang::set(&host.language);
            self.forms = Forms::build();
        }
        if !self.started || self.reopen {
            self.started = true;
            self.reopen = false;
            // Keeps e.g. "Deleted ..." visible over the profile that opens instead.
            let notice = self.notice.take();
            let first = host
                .active
                .clone()
                .or_else(|| host.profiles.first().cloned());
            match first {
                Some(name) => self.load(name),
                None => self.selected = None,
            }
            self.notice = notice;
        }
        self.track_edits();
        self.follow_active(host);

        self.nav(ui, host);
        match self.page {
            Page::Profiles => self.profiles_page(ui, host),
            page => {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                Frame::new()
                                    .inner_margin(Margin {
                                        left: S6 as i8,
                                        right: S6 as i8,
                                        top: S5 as i8,
                                        bottom: S6 as i8,
                                    })
                                    .show(ui, |ui| {
                                        let max = if matches!(page, Page::Styles | Page::Cursor) {
                                            STYLES_WIDTH
                                        } else {
                                            PAGE_WIDTH
                                        };
                                        ui.set_max_width(ui.available_width().min(max));
                                        if let Some(error) = &self.page_error {
                                            ui.label(
                                                RichText::new(format!("● {error}")).color(DANGER),
                                            );
                                            ui.add_space(S2);
                                        }
                                        match page {
                                            Page::Home => self.library(ui, host),
                                            Page::Styles => self.styles(ui, host),
                                            Page::Cursor => self.cursor_page(ui, host),
                                            Page::Settings => self.settings(ui, host),
                                            _ => self.about(ui, host),
                                        }
                                    });
                            });
                    });
            }
        }

        self.name_dialog(ui.ctx(), host);
        self.obs_dialog(ui.ctx(), host);
        self.dialogs(ui.ctx());
        self.shortcuts(ui.ctx());
        self.sync_preview(ui.ctx());
    }

    /// Styles and Cursor edit what is on the overlay, so a Save there can't land in the profile
    /// that was merely open before. Unsaved changes stay with their profile.
    fn follow_active(&mut self, host: &HostView) {
        if matches!(self.page, Page::Styles | Page::Cursor)
            && self.selected.is_some()
            && !self.dirty()
            && let Some(active) = &host.active
            && self.selected.as_ref() != Some(active)
        {
            self.load(active.clone());
        }
    }

    /// Profiles and Styles as tabs, the overlay's state, and the rest in a menu.
    fn nav(&mut self, ui: &mut Ui, host: &HostView) {
        egui::Panel::top("nav")
            .resizable(false)
            .exact_size(52.0)
            .frame(
                Frame::new()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(Margin::symmetric(S4 as i8, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = S1;
                    ui.label(semibold("Inlay", HEADING));
                    ui.add_space(S4);
                    let in_editor = self.page == Page::Profiles;
                    let dirty = self.dirty();
                    for (page, code, label) in [
                        (Page::Home, icon::PROFILES, t("Profiles")),
                        (Page::Styles, icon::STYLES, t("Styles")),
                        (Page::Cursor, icon::CURSOR, t("Cursor")),
                    ] {
                        let selected = self.page == page || (page == Page::Home && in_editor);
                        let unsaved =
                            (dirty && page == Page::Home).then_some((ACCENT, t("unsaved changes")));
                        ui.allocate_ui(vec2(132.0, 32.0), |ui| {
                            if nav_item(ui, selected, code, label, unsaved).clicked() {
                                self.page = page;
                                self.page_error = None;
                            }
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = S2;
                        ui.menu_button(glyph(icon::SETTINGS, ICON, MUTED), |ui| {
                            for (page, code, label) in [
                                (Page::Settings, icon::SETTINGS, t("Settings")),
                                (Page::About, icon::ABOUT, t("About Inlay")),
                            ] {
                                if ui.button(format!("{code}  {label}")).clicked() {
                                    self.page = page;
                                    self.page_error = None;
                                }
                            }
                            ui.separator();
                            if ui
                                .button(format!("{}  {}", icon::POWER, t(t("Quit Inlay"))))
                                .clicked()
                            {
                                self.request_quit();
                            }
                        })
                        .response
                        .on_hover_text(t("Settings, About, Quit"));
                        let (color, mode) = match host.display {
                            Display::Screen => (GREEN_LIGHT, t("On screen")),
                            Display::Obs => (GREEN_LIGHT, t("Only in OBS")),
                            Display::Hidden => (FAINT, t("Hidden")),
                        };
                        let profile = host.active.as_deref().unwrap_or(t("No profile"));
                        let status = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(format!("{mode} · {profile}"))
                                        .size(SMALL)
                                        .color(MUTED),
                                )
                                .truncate()
                                .sense(Sense::click()),
                            )
                            .on_hover_text(t("Where the overlay shows · change on Profiles"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.label(RichText::new("●").size(9.0).color(color));
                        if status.clicked() {
                            self.page = Page::Home;
                        }
                    });
                });
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.confirm else {
            return;
        };
        let (title, text, yes, alt) = match confirm {
            Confirm::Discard(_) => (
                t("Unsaved changes"),
                tr!(
                    "Discard unsaved changes to \"{}\"?",
                    self.selected.as_deref().unwrap_or_default()
                ),
                t("Discard"),
                None,
            ),
            Confirm::Delete(name) => (
                t("Delete profile"),
                tr!(
                    "Delete \"{}\"? This removes {}.toml from the profiles folder.",
                    name,
                    name
                ),
                t("Delete"),
                None,
            ),
            Confirm::Close => (
                t("Unsaved changes"),
                tr!(
                    "\"{}\" has unsaved changes.",
                    self.selected.as_deref().unwrap_or_default()
                ),
                t("Discard and close"),
                Some(t("Save and close")),
            ),
        };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("confirm")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(semibold(title, HEADING + 1.0));
            ui.add_space(S2);
            ui.label(text);
            ui.add_space(S4);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button =
                    |text: RichText| egui::Button::new(text).min_size(vec2(0.0, CONTROL_HEIGHT));
                if let Some(alt) = alt
                    && ui.add(primary(alt)).clicked()
                {
                    choice = Some(2);
                }
                if ui.add(button(RichText::new(yes).color(DANGER))).clicked() {
                    choice = Some(1);
                }
                if ui.add(button(RichText::new(t("Cancel")))).clicked() {
                    choice = Some(0);
                }
            });
        });
        if modal.should_close() && choice.is_none() {
            choice = Some(0);
        }
        let Some(choice) = choice else {
            return;
        };
        let confirm = self.confirm.take().expect("checked above");
        match (confirm, choice) {
            (Confirm::Close, 0) => self.quit = false,
            (_, 0) => {}
            (Confirm::Discard(then), _) => {
                self.discard();
                match then {
                    Then::Open(name) => self.load(name),
                    Then::Name(mode) => self.start_naming(mode),
                }
            }
            (Confirm::Delete(name), _) => self.commands.push(Command::Delete(name)),
            (Confirm::Close, 1) => {
                self.discard();
                self.close = true;
            }
            (Confirm::Close, _) => {
                self.close_after_save = true;
                self.save();
            }
        }
    }

    /// Applies what the overlay answered to `command`.
    pub fn on_result(&mut self, command: Command, outcome: Outcome, host_active: Option<&str>) {
        match (command, outcome) {
            (Command::Open(name), Ok(Reply::Profile(profile))) => {
                if self.selected.as_deref() == Some(name.as_str()) {
                    self.saved = profile.clone();
                    self.profile = Some(profile);
                    self.last_seen = self.profile.clone();
                }
            }
            (Command::Open(name), Err(e)) => {
                if self.selected.as_deref() == Some(name.as_str()) {
                    self.error = Some(e);
                }
            }
            (Command::Thumbnail(name), result) => self.library.on_result(name, result),
            (Command::Save { name, profile }, Ok(_)) => {
                self.library.forget(&name);
                self.saved = profile;
                self.previewed = None;
                self.notice = Some(if host_active == Some(name.as_str()) {
                    t("Saved — the overlay updated.").into()
                } else {
                    t("Saved.").into()
                });
                if std::mem::take(&mut self.close_after_save) {
                    self.close = true;
                }
            }
            (Command::Save { .. }, Err(e)) => {
                self.error = Some(e);
                if std::mem::take(&mut self.close_after_save) {
                    self.quit = false;
                }
            }
            (Command::Preview(_), result) => {
                self.preview_error = result.err();
            }
            (Command::Render { profile, .. }, result) => {
                if !self.styles.on_result(&profile, &result) {
                    self.screen.on_result(result)
                }
            }
            (Command::Arrange(profile), result) => {
                if !self.styles.on_arranged(&profile, &result) {
                    self.arrange.on_result(result)
                }
            }
            (Command::ListGames, Ok(Reply::Games { games, running })) => {
                self.games.games = games;
                self.games.running = running;
            }
            (Command::SetGame { .. }, Ok(_)) => self.commands.push(Command::ListGames),
            (Command::ListStyles, Ok(Reply::Styles(files))) => {
                self.styles.on_files(files, &mut self.commands)
            }
            (Command::PickDrawing, Ok(Reply::Drawing(Some(svg)))) => self.styles.on_drawing(svg),
            (Command::SaveStyle { .. } | Command::DeleteStyle(_) | Command::ImportStyle, Ok(_)) => {
                self.commands.push(Command::ListStyles)
            }
            (Command::Activate(name), Ok(_)) => {
                self.page_error = None;
                self.notice = Some(tr!("\"{}\" is now on the overlay.", name));
            }
            (Command::Activate(_), Err(e)) => {
                self.page_error = Some(e.clone());
                self.error = Some(e);
            }
            (Command::Create(to), result) => self.named(to, result, t("Created \"{}\".")),
            (Command::Duplicate { to, .. }, result) => {
                self.named(to, result, t("Copied to \"{}\"."))
            }
            (Command::Rename { from, to }, result) => {
                self.library.forget(&from);
                self.named(to, result, t("Renamed to \"{}\"."))
            }
            (Command::Delete(name), Ok(_)) => {
                self.library.forget(&name);
                self.profile = None;
                self.selected = None;
                self.reopen = true;
                self.notice = Some(tr!("Deleted \"{}\".", name));
            }
            (Command::SetHotkey(spec), result) => self.hotkey.on_result(&spec, result),
            (Command::CheckUpdate, result) => {
                self.update = Some(result.map(|reply| match reply {
                    Reply::Update(version) => version,
                    _ => None,
                }))
            }
            (Command::RunUpdate, Err(e)) => self.update = Some(Err(e)),
            (Command::SetupObs(_), result) => {
                if let Some(setup) = &mut self.obs {
                    setup.on_result(result.map(|reply| match reply {
                        Reply::Obs(scenes) => tr!("Done. New in OBS: {}.", scenes.join(", ")),
                        _ => t("Done.").into(),
                    }));
                }
            }
            (Command::CreateShortcut, result) => {
                self.shortcut_made = result.is_ok();
                self.page_error = result.err();
            }
            (
                Command::SetDisplay(_)
                | Command::SetHideFromCapture(_)
                | Command::SetShowWindowAtStart(_)
                | Command::StoreCursorPreset { .. }
                | Command::SetStartWithWindows(_)
                | Command::SetScreen { .. }
                | Command::OpenProfilesFolder
                | Command::OpenLogsFolder,
                result,
            ) => self.page_error = result.err(),
            (_, Err(e)) => self.error = Some(e),
            (_, Ok(_)) => {}
        }
    }
}

/// A sidebar-style row; `mark` is a dot on the right and what it means.
pub(super) fn nav_item(
    ui: &mut Ui,
    selected: bool,
    code: &str,
    label: &str,
    mark: Option<(egui::Color32, &str)>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = response.hovered();
        if selected || hovered {
            let fill = if selected { PANEL_2 } else { PANEL };
            painter.rect_filled(rect, R_CONTROL, fill);
        }
        let color = if selected || hovered { TEXT } else { MUTED };
        let left = rect.left() + S3;
        painter.text(
            egui::pos2(left, rect.center().y),
            egui::Align2::LEFT_CENTER,
            code,
            egui::FontId::new(ICON, egui::FontFamily::Name(ICONS.into())),
            if selected { ACCENT } else { color },
        );
        let family = if selected {
            egui::FontFamily::Name(SEMIBOLD.into())
        } else {
            egui::FontFamily::Proportional
        };
        let text_clip = rect.with_max_x(rect.right() - if mark.is_some() { S5 } else { S2 });
        painter.with_clip_rect(text_clip).text(
            egui::pos2(left + ICON + S3, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::new(BODY, family),
            color,
        );
        if let Some((color, _)) = mark {
            painter.circle_filled(egui::pos2(rect.right() - S3, rect.center().y), 3.5, color);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                R_CONTROL,
                Stroke::new(1.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
    }
    let label = match mark {
        Some((_, meaning)) => format!("{label}, {meaning}"),
        None => label.to_owned(),
    };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, &label));
    response
}
