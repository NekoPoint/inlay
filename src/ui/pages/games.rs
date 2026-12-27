//! Games tab of the profile editor: apps that switch the overlay to this profile while in front.

use crate::lang::t;
use egui::Ui;

use super::{S2, S3, SMALL, card, icon, icon_button, muted};
use crate::games::Games;
use crate::ui::host::Command;

#[derive(Default)]
pub struct GamesState {
    pub(super) games: Games,
    pub(super) running: Vec<String>,
    typed: String,
}

impl GamesState {
    pub fn show(&mut self, ui: &mut Ui, profile: &str, commands: &mut Vec<Command>) {
        card(ui, t("Games"), |ui| {
            ui.label(muted(t(
                "While one of these apps is in front, the overlay uses this profile. \
                 Leave it and the previous profile comes back.",
            )));
            ui.add_space(S3);
            let mine: Vec<&String> = self
                .games
                .iter()
                .filter(|(_, p)| *p == profile)
                .map(|(exe, _)| exe)
                .collect();
            if mine.is_empty() {
                ui.label(muted(t("No games yet.")).size(SMALL));
            }
            for exe in mine {
                ui.horizontal(|ui| {
                    if ui.add(icon_button(icon::CLOSE, t("Remove"))).clicked() {
                        commands.push(Command::SetGame {
                            exe: exe.clone(),
                            profile: None,
                        });
                    }
                    ui.label(exe);
                });
            }
            ui.add_space(S3);
            let mut add = None;
            ui.horizontal(|ui| {
                ui.menu_button(t("+ Add a running app"), |ui| {
                    if self.running.is_empty() {
                        ui.label(muted(t("Start the game, then open this list again.")));
                    }
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for exe in &self.running {
                                if ui.button(exe).clicked() {
                                    add = Some(exe.clone());
                                    ui.close();
                                }
                            }
                        });
                });
                if ui.button(t("Refresh")).clicked() {
                    commands.push(Command::ListGames);
                }
            });
            ui.add_space(S2);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.typed)
                        .hint_text("game.exe")
                        .desired_width(200.0),
                );
                let exe = self.typed.trim();
                let valid = exe.to_lowercase().ends_with(".exe") && !exe.contains(['\\', '/']);
                if ui
                    .add_enabled(valid, egui::Button::new(t("Add by name")))
                    .clicked()
                {
                    add = Some(exe.to_owned());
                    self.typed.clear();
                }
            });
            if let Some(exe) = add {
                commands.push(Command::SetGame {
                    exe,
                    profile: Some(profile.to_owned()),
                });
            }
        });
    }
}
