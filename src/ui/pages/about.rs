//! About page: what this is, its version, and where the project and logs live.

use crate::lang::t;
use crate::tr;
use egui::{
    Align2, Color32, ColorImage, CursorIcon, FontFamily, FontId, Image, OpenUrl, RichText, Sense,
    TextureHandle, TextureOptions, Ui, vec2,
};

use super::{
    AppUi, BODY, HOVER, ICON, ICONS, MUTED, R_CONTROL, S1, S3, S4, S5, SMALL, TEXT, TITLE, group,
    hairline, icon, muted, semibold,
};
use crate::ui::host::{Command, HostView};

const REPOSITORY: &str = "https://github.com/NekoPoint/inlay";

const ICON_FILE: &[u8] = include_bytes!("../../../assets/brand/inlay-128.png");
const ICON_SIZE: f32 = 56.0;
const LINK_HEIGHT: f32 = 44.0;

/// The icon as a texture, made when the page first opens.
#[derive(Default)]
pub struct AboutState {
    icon: Option<TextureHandle>,
}

impl AppUi {
    pub(super) fn about(&mut self, ui: &mut Ui, host: &HostView) {
        let icon = self
            .about
            .icon
            .get_or_insert_with(|| load_icon(ui.ctx()))
            .clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S4;
            ui.add(Image::new(&icon).fit_to_exact_size(vec2(ICON_SIZE, ICON_SIZE)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = S1;
                ui.add_space(S1);
                ui.label(semibold("Inlay", TITLE));
                ui.label(muted(tr!("Version {}", host.version)).size(SMALL));
            });
        });
        ui.add_space(S3);
        ui.label(
            RichText::new(t(
                "Shows your keyboard, mouse and gamepad input on top of any app or game.",
            ))
            .color(MUTED),
        );
        ui.add_space(S5);

        group(ui, "", |ui| {
            link_row(
                ui,
                icon::NEWS,
                t("What's new"),
                &format!("{REPOSITORY}/releases"),
            );
            link_row(ui, icon::CODE, t("Source code"), REPOSITORY);
            if row(
                ui,
                icon::FOLDER,
                t("Open logs folder"),
                icon::CHEVRON,
                t("Daily log files of this app"),
            ) {
                self.commands.push(Command::OpenLogsFolder);
            }
        });
    }
}

fn link_row(ui: &mut Ui, code: &str, label: &str, url: &str) {
    if row(ui, code, label, icon::OPEN, url) {
        ui.ctx().open_url(OpenUrl::new_tab(url));
    }
}

/// A full-width clickable row in a group; true when clicked. `hint` shows on hover.
fn row(ui: &mut Ui, code: &str, label: &str, trail: &str, hint: &str) -> bool {
    if ui.min_rect().height() > 1.0 {
        hairline(ui);
    }
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), LINK_HEIGHT), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect.expand2(vec2(S4 - S1, -S1)), R_CONTROL, HOVER);
    }
    let icons = FontId::new(ICON, FontFamily::Name(ICONS.into()));
    let body = FontId::proportional(BODY);
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        code,
        icons.clone(),
        MUTED,
    );
    let text_left = rect.left_center() + vec2(ICON + S3, 0.0);
    painter.text(text_left, Align2::LEFT_CENTER, label, body.clone(), TEXT);
    let trail_color = if response.hovered() { TEXT } else { MUTED };
    let small_icons = FontId::new(SMALL, FontFamily::Name(ICONS.into()));
    painter.text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        trail,
        small_icons,
        trail_color,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}

fn load_icon(ctx: &egui::Context) -> TextureHandle {
    let image = eframe::icon_data::from_png_bytes(ICON_FILE)
        .map(|icon| {
            let size = [icon.width as usize, icon.height as usize];
            ColorImage::from_rgba_unmultiplied(size, &icon.rgba)
        })
        // Without it the page still works.
        .unwrap_or_else(|_| ColorImage::filled([1, 1], Color32::TRANSPARENT));
    ctx.load_texture("app-icon", image, TextureOptions::LINEAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_icon_decodes() {
        let icon = eframe::icon_data::from_png_bytes(ICON_FILE).unwrap();
        assert_eq!((icon.width, icon.height), (128, 128));
    }
}
