//! "Set up OBS": a few questions, then Inlay builds the scenes itself.

use crate::lang::t;
use crate::tr;
use egui::{Align, Id, Layout, Ui, vec2};

use super::library::choice;
use super::{
    AppUi, BODY, CONTROL_HEIGHT, DANGER, HEADING, ICON, MUTED, S2, S3, S4, SMALL, icon, muted,
    primary, semibold, toggle,
};
use crate::obs::{Answers, ENABLE_HINT};
use crate::ui::host::{Command, HostView};

pub struct ObsSetup {
    answers: Answers,
    working: bool,
    result: Option<Result<String, String>>,
}

impl ObsSetup {
    fn new(host: &HostView) -> Self {
        Self {
            answers: Answers {
                whole_screen: true,
                on_screen: false,
                screens: vec![host.main_monitor],
                overlay: true,
                cursor: true,
                switch: true,
            },
            working: false,
            result: None,
        }
    }

    pub(super) fn on_result(&mut self, result: Result<String, String>) {
        self.working = false;
        self.result = Some(result);
    }
}

fn question(ui: &mut Ui, text: &str) {
    ui.add_space(S4);
    ui.label(semibold(text, BODY + 1.0));
    ui.add_space(S2);
}

/// Two cards side by side; `value` is true for the first.
fn either(ui: &mut Ui, value: &mut bool, cards: [(&str, &str, &str); 2]) {
    ui.columns(2, |columns| {
        for (column, (i, (code, title, text))) in columns.iter_mut().zip(cards.iter().enumerate()) {
            if choice(column, *value == (i == 0), code, title, text) {
                *value = i == 0;
            }
        }
    });
}

fn switch(ui: &mut Ui, on: &mut bool, text: &str) {
    ui.horizontal(|ui| {
        ui.add(toggle(on));
        ui.label(text);
    });
}

fn form(ui: &mut Ui, answers: &mut Answers, host: &HostView) {
    question(ui, t("What should viewers see?"));
    either(
        ui,
        &mut answers.whole_screen,
        [
            (icon::SCREEN, t("My whole screen"), t("Any game or window.")),
            (
                icon::WINDOW,
                t("Only the game"),
                t("Fullscreen or borderless."),
            ),
        ],
    );

    question(ui, t("Do you want to see the overlay while you play?"));
    either(
        ui,
        &mut answers.on_screen,
        [
            (
                icon::SCREEN,
                t("Yes, on my screen too"),
                t("Over the game, for you and viewers."),
            ),
            (
                icon::HIDDEN,
                t("No, only viewers"),
                t("Your screen stays clean."),
            ),
        ],
    );

    question(ui, t("What should be added in OBS?"));
    if answers.whole_screen && answers.on_screen {
        ui.label(muted(t(
            "Nothing extra: the screen capture already films what is on your screen.",
        )));
    } else {
        switch(ui, &mut answers.overlay, t("Keyboard and mouse"));
        switch(
            ui,
            &mut answers.cursor,
            t("Cursor effects, as set on the Cursor page"),
        );
    }

    if host.monitors.len() > 1 {
        question(ui, t("Which screens do you play on?"));
        for (i, monitor) in host.monitors.iter().enumerate() {
            let [left, top, right, bottom] = monitor.bounds;
            let main = if monitor.primary { t(", main") } else { "" };
            let mut on = answers.screens.contains(&i);
            let was = on;
            let text = tr!(
                "Screen {}  ·  {}×{}{}",
                i + 1,
                right - left,
                bottom - top,
                main
            );
            switch(ui, &mut on, &text);
            if on != was {
                answers.screens.retain(|s| *s != i);
                if on {
                    answers.screens.push(i);
                    answers.screens.sort_unstable();
                }
            }
        }
    }

    ui.add_space(S4);
    switch(
        ui,
        &mut answers.switch,
        t("Open the new scene in OBS when done"),
    );
}

impl AppUi {
    pub(super) fn open_obs_setup(&mut self, host: &HostView) {
        self.obs = Some(ObsSetup::new(host));
    }

    pub(super) fn obs_dialog(&mut self, ctx: &egui::Context, host: &HostView) {
        let Some(setup) = &mut self.obs else {
            return;
        };
        let mut close = false;
        let mut run = false;
        let height = ctx.content_rect().height() - 230.0;
        let modal = egui::Modal::new(Id::unique("obs")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(semibold(t("Set up OBS"), HEADING + 1.0));
            ui.label(muted(t(
                "Inlay makes its own scenes; yours stay as they are.",
            )));
            egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| form(ui, &mut setup.answers, host));
            ui.add_space(S3);
            match &setup.result {
                Some(Ok(text)) => {
                    ui.label(text);
                }
                Some(Err(e)) => {
                    ui.colored_label(DANGER, e);
                }
                None => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(super::glyph(icon::ABOUT, ICON - 4.0, MUTED));
                        ui.label(muted(tr!("First time only. {}", t(ENABLE_HINT))).size(SMALL));
                    });
                }
            }
            ui.add_space(S3);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = S2;
                let ready = !setup.working && !setup.answers.screens.is_empty();
                let label = if setup.working {
                    t("Setting up…")
                } else {
                    t("Set up")
                };
                run = ui.add_enabled(ready, primary(label)).clicked();
                let cancel = egui::Button::new(t("Close")).min_size(vec2(0.0, CONTROL_HEIGHT));
                close = ui.add(cancel).clicked();
            });
        });
        if run {
            setup.working = true;
            setup.result = None;
            self.commands.push(Command::SetupObs(setup.answers.clone()));
        }
        if close || modal.should_close() {
            self.obs = None;
        }
    }
}

#[cfg(test)]
impl ObsSetup {
    /// For the screenshot: the branch with every question.
    pub(super) fn game_only(&mut self) {
        self.answers.whole_screen = false;
    }
}
