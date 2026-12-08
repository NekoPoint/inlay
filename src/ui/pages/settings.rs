//! Settings page: hotkey (record new keys, remove, or reset), overlay window, start options.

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
        page_header(ui, "Settings", |_| {});
        group(ui, "Hotkey", |ui| {
            setting_row(
                ui,
                icon::KEYBOARD,
                "Show or hide the overlay",
                Some("Works in any app, including games."),
                |ui| {
                    if let Some(command) = self.hotkey.show(ui, host) {
                        self.commands.push(command);
                    }
                },
            );
            self.hotkey.status(ui, host);
        });
        ui.add_space(S5);
        group(ui, "Overlay", |ui| {
            let on_screen = host.display == Display::Screen;
            let mut hide = host.hide_from_capture;
            let toggled = setting_row(
                ui,
                icon::CAMERA,
                "Hide from recordings",
                Some(if on_screen {
                    "You see the overlay; screenshots and screen recordings don't."
                } else {
                    "Only for the overlay on screen."
                }),
                |ui| ui.add_enabled(on_screen, toggle(&mut hide)).changed(),
            );
            if toggled {
                self.commands.push(Command::SetHideFromCapture(hide));
            }
        });
        ui.add_space(S5);
        group(ui, "Start", |ui| {
            let mut at_start = host.show_window_at_start;
            if setting_row(ui, icon::WINDOW, "Open this window at start", None, |ui| {
                ui.add(toggle(&mut at_start)).changed()
            }) {
                self.commands.push(Command::SetShowWindowAtStart(at_start));
            }
            let mut with_windows = host.start_with_windows;
            if setting_row(ui, icon::START, "Start with Windows", None, |ui| {
                ui.add(toggle(&mut with_windows)).changed()
            }) {
                self.commands
                    .push(Command::SetStartWithWindows(with_windows));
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
            Ok(_) if spec.is_empty() => (true, "Hotkey removed.".into()),
            Ok(_) => (true, format!("Hotkey is now {spec}.")),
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
                        ui.label("Press the new keys…");
                        ui.label(muted("Esc cancels").size(SMALL));
                    });
                });
            self.capture(ui);
        } else if let Some(pending) = self.pending.clone() {
            if ui.button("Cancel").clicked() {
                self.pending = None;
            }
            if ui.add(primary("Use it")).clicked() {
                command = Some(Command::SetHotkey(pending.clone()));
            }
            kbd(ui, &pending);
        } else {
            if host.hotkey != host.default_hotkey
                && ui
                    .button(glyph(icon::RESET, ICON - 2.0, TEXT))
                    .on_hover_text(format!("Reset to {}", host.default_hotkey))
                    .clicked()
            {
                command = Some(Command::SetHotkey(host.default_hotkey.to_owned()));
            }
            if !host.hotkey.is_empty()
                && ui
                    .button("Remove")
                    .on_hover_text("No hotkey; show and hide from here or the tray")
                    .clicked()
            {
                command = Some(Command::SetHotkey(String::new()));
            }
            if ui.button("Change").clicked() {
                self.capturing = true;
                self.message = None;
            }
            if host.hotkey.is_empty() {
                ui.label(muted("None"));
            } else {
                kbd(ui, &host.hotkey);
            }
        }
        command
    }

    /// What went wrong or changed, under the row.
    pub fn status(&self, ui: &mut Ui, host: &HostView) {
        let problem = (!self.capturing && !host.hotkey.is_empty() && !host.hotkey_registered)
            .then_some((false, "Not active: another app may use it. Pick another."));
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
                    "Add Ctrl, Alt or Shift, or use an F-key alone.".into(),
                ));
                continue;
            }
            parts.push(name);
            let spec = parts.join("+");
            if HotKey::from_str(&spec).is_err() {
                self.message = Some((false, format!("{spec} can't be used as a hotkey.")));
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
