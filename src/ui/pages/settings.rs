//! Settings page: hotkey (record new keys, remove, or reset), overlay window, start options.

use crate::lang::t;
use crate::tr;
use std::str::FromStr;

use egui::{Event, Frame, Key, Margin, RichText, Stroke, Ui};
use global_hotkey::hotkey::HotKey;

use super::{
    ACCENT, AppUi, DANGER, GREEN_LIGHT, ICON, PANEL_2, R_CONTROL, S3, S5, SMALL, TEXT, glyph,
    group, icon, kbd, muted, page_header, primary, setting_row, toggle,
};
use crate::settings::Display;
use crate::ui::host::{Command, HostView, Outcome};

impl AppUi {
    pub(super) fn settings(&mut self, ui: &mut Ui, host: &HostView) {
        page_header(ui, t("Settings"), |_| {});
        group(ui, "", |ui| {
            let mut code = host.language.clone();
            let current = crate::lang::ALL.iter().find(|(c, _)| *c == code);
            setting_row(ui, icon::LANGUAGE, t("Language"), None, |ui| {
                super::combo("language")
                    .selected_text(current.map_or(t("As in Windows"), |(_, name)| *name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut code, String::new(), t("As in Windows"));
                        for (c, name) in crate::lang::ALL {
                            ui.selectable_value(&mut code, c.to_owned(), name);
                        }
                    });
            });
            if code != host.language {
                self.commands.push(Command::SetLanguage(code));
            }
        });
        ui.add_space(S5);
        group(ui, t("Hotkey"), |ui| {
            setting_row(
                ui,
                icon::KEYBOARD,
                t("Show or hide the overlay"),
                Some(t("Works in any app, including games.")),
                |ui| {
                    if let Some(command) = self.hotkey.show(ui, host) {
                        self.commands.push(command);
                    }
                },
            );
            self.hotkey.status(ui, host);
        });
        ui.add_space(S5);
        group(ui, t("Overlay"), |ui| {
            let on_screen = host.display == Display::Screen;
            let mut hide = host.hide_from_capture;
            let toggled = setting_row(
                ui,
                icon::CAMERA,
                t("Hide from recordings"),
                Some(if on_screen {
                    t("You see the overlay; screenshots and screen recordings don't.")
                } else {
                    t("Only for the overlay on screen.")
                }),
                |ui| ui.add_enabled(on_screen, toggle(&mut hide)).changed(),
            );
            if toggled {
                self.commands.push(Command::SetHideFromCapture(hide));
            }
        });
        ui.add_space(S5);
        group(ui, t("Screens"), |ui| {
            for m in &host.monitors {
                let [left, top, right, bottom] = m.bounds;
                let title = tr!(
                    "Monitor {}{} · {} × {}",
                    m.index + 1,
                    if m.primary { t(" (primary)") } else { "" },
                    right - left,
                    bottom - top
                );
                if m.index == host.main_monitor {
                    let note = t("The active profile. Move it in the profile's Placement tab.");
                    setting_row(ui, icon::WINDOW, &title, Some(note), |ui| {
                        ui.label(muted(t("Main overlay")));
                    });
                    continue;
                }
                let current = host.screens.get(&m.index.to_string());
                let mut picked = current.cloned();
                setting_row(ui, icon::WINDOW, &title, None, |ui| {
                    egui::ComboBox::from_id_salt(("screen", m.index))
                        .selected_text(picked.as_deref().unwrap_or(t("The active profile")))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut picked, None, t("The active profile"));
                            for name in &host.profiles {
                                ui.selectable_value(&mut picked, Some(name.clone()), name);
                            }
                        });
                });
                if picked.as_ref() != current {
                    self.commands.push(Command::SetScreen {
                        monitor: m.index,
                        profile: picked,
                    });
                }
            }
            if host.monitors.len() < 2 {
                ui.label(
                    muted(t("Plug in a second monitor to show the overlay there too.")).size(SMALL),
                );
            } else {
                ui.label(
                    muted(t("In the profile editor, pick the screen at the top to choose its widgets. Pick another profile here only to show something else entirely."))
                        .size(SMALL),
                );
            }
        });
        ui.add_space(S5);
        group(ui, t("Start"), |ui| {
            let mut at_start = host.show_window_at_start;
            if setting_row(
                ui,
                icon::WINDOW,
                t("Open this window at start"),
                None,
                |ui| ui.add(toggle(&mut at_start)).changed(),
            ) {
                self.commands.push(Command::SetShowWindowAtStart(at_start));
            }
            let mut with_windows = host.start_with_windows;
            if setting_row(ui, icon::START, t("Start with Windows"), None, |ui| {
                ui.add(toggle(&mut with_windows)).changed()
            }) {
                self.commands
                    .push(Command::SetStartWithWindows(with_windows));
            }
            let done = self.shortcut_made.then_some(t("Shortcut created."));
            if setting_row(ui, icon::WINDOW, t("Desktop shortcut"), done, |ui| {
                ui.button(t("Create desktop shortcut")).clicked()
            }) {
                self.commands.push(Command::CreateShortcut);
            }
        });
        ui.add_space(S5);
        group(ui, t("Updates"), |ui| {
            let available = match &self.update {
                Some(Ok(Some(version))) => Some(version.clone()),
                _ => None,
            };
            let status = match &self.update {
                None => tr!("You have Inlay {}.", host.version),
                Some(Ok(None)) => tr!("Inlay {} is the latest version.", host.version),
                Some(Ok(Some(v))) if self.dirty() => {
                    tr!(
                        "Inlay {} is available. Save or discard your changes first.",
                        v
                    )
                }
                Some(Ok(Some(v))) => tr!(
                    "Inlay {} is available. Update now? Profiles, styles and settings stay.",
                    v
                ),
                Some(Err(e)) => crate::lang::error(e),
            };
            let can_update = !self.dirty();
            let mut update_now = false;
            let check = setting_row(ui, icon::START, t("Updates"), Some(&status), |ui| {
                if available.is_some() {
                    update_now = ui
                        .add_enabled(can_update, primary(t("Update now")))
                        .clicked();
                }
                ui.button(t("Check for updates")).clicked()
            });
            if update_now {
                self.commands.push(Command::RunUpdate);
            } else if check {
                self.commands.push(Command::CheckUpdate);
            }
        });
    }
}

#[derive(Default)]
pub struct HotkeyState {
    capturing: bool,
    /// Recorded keys waiting for "Use it".
    pending: Option<String>,
    message: Option<(bool, String)>,
}

impl HotkeyState {
    pub fn on_result(&mut self, spec: &str, outcome: Outcome) {
        self.message = Some(match outcome {
            Ok(_) if spec.is_empty() => (true, t("Hotkey removed.").into()),
            Ok(_) => (true, tr!("Hotkey is now {}.", spec)),
            Err(e) => (false, e),
        });
        if self.message.as_ref().is_some_and(|(ok, _)| *ok) {
            self.pending = None;
        }
    }

    /// The row's controls, laid out right to left.
    pub fn show(&mut self, ui: &mut Ui, host: &HostView) -> Option<Command> {
        let mut command = None;
        if self.capturing {
            Frame::new()
                .fill(PANEL_2)
                .stroke(Stroke::new(1.0, ACCENT))
                .corner_radius(R_CONTROL)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(t("Press the new keys…"));
                        ui.label(muted(t("Esc cancels")).size(SMALL));
                    });
                });
            self.capture(ui);
        } else if let Some(pending) = self.pending.clone() {
            if ui.button(t("Cancel")).clicked() {
                self.pending = None;
            }
            if ui.add(primary(t("Use it"))).clicked() {
                command = Some(Command::SetHotkey(pending.clone()));
            }
            kbd(ui, &pending);
        } else {
            if host.hotkey != host.default_hotkey
                && ui
                    .button(glyph(icon::RESET, ICON - 2.0, TEXT))
                    .on_hover_text(tr!("Reset to {}", host.default_hotkey))
                    .clicked()
            {
                command = Some(Command::SetHotkey(host.default_hotkey.to_owned()));
            }
            if !host.hotkey.is_empty()
                && ui
                    .button(t("Remove"))
                    .on_hover_text(t("No hotkey; show and hide from here or the tray"))
                    .clicked()
            {
                command = Some(Command::SetHotkey(String::new()));
            }
            if ui.button(t("Change")).clicked() {
                self.capturing = true;
                self.message = None;
            }
            if host.hotkey.is_empty() {
                ui.label(muted(t("None")));
            } else {
                kbd(ui, &host.hotkey);
            }
        }
        command
    }

    /// What went wrong or changed, under the row.
    pub fn status(&self, ui: &mut Ui, host: &HostView) {
        let problem = (!self.capturing && !host.hotkey.is_empty() && !host.hotkey_registered)
            .then_some((
                false,
                t("Not active: another app may use it. Pick another."),
            ));
        let message = self.message.as_ref().map(|(ok, text)| (*ok, text.as_str()));
        for (ok, text) in [problem, message].into_iter().flatten() {
            ui.horizontal(|ui| {
                ui.add_space(ICON + S3);
                ui.label(RichText::new(text).size(SMALL).color(if ok {
                    GREEN_LIGHT
                } else {
                    DANGER
                }));
            });
            ui.add_space(S3);
        }
    }

    fn capture(&mut self, ui: &mut Ui) {
        let events = ui.input(|i| i.events.clone());
        for event in events {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if key == Key::Escape && !modifiers.any() {
                self.capturing = false;
                return;
            }
            let mut parts: Vec<&str> = Vec::new();
            if modifiers.ctrl {
                parts.push("Ctrl");
            }
            if modifiers.alt {
                parts.push("Alt");
            }
            if modifiers.shift {
                parts.push("Shift");
            }
            let name = key.name();
            let f_key = name.starts_with('F') && name[1..].parse::<u8>().is_ok();
            // A bare letter or digit would stop that key from typing anywhere.
            if parts.is_empty() && !f_key {
                self.message = Some((
                    false,
                    t("Add Ctrl, Alt or Shift, or use an F-key alone.").into(),
                ));
                continue;
            }
            parts.push(name);
            let spec = parts.join("+");
            if HotKey::from_str(&spec).is_err() {
                self.message = Some((false, tr!("{} can't be used as a hotkey.", spec)));
                continue;
            }
            self.pending = Some(spec);
            self.capturing = false;
            self.message = None;
            return;
        }
        // Clicking elsewhere ends recording.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.capturing = false;
        }
    }
}
