//! The style editor: a look built from nothing or from any saved one, with the key's outline drawn by
//! hand, the overlay's own renderer as the preview, and CSS as the file.

use crate::lang::t;
use egui::{Color32, Pos2, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Map, Value, json};

use super::fields::form;
use super::my_styles::{apply, card_profile};
use super::styles::{StylesState, with_defaults};
use super::{
    ACCENT, BORDER, DANGER, MUTED, R_CONTROL, S2, S3, S4, SMALL, STAGE, TEXT, card, muted, primary,
    semibold,
};
use crate::ui::host::{Command, name_problem};
use crate::ui::schema::FieldSpec;

const SIDE: f32 = 260.0;
/// Screen px within which a press takes a corner.
const REACH: f32 = 14.0;
/// The preview's key in the card cache.
pub(super) const PREVIEW: &str = "studio";

pub struct Studio {
    /// The widget table being styled: `widget`, `style` and overrides.
    pub(super) node: Map<String, Value>,
    pub(super) name: String,
    /// The preview last asked for.
    sent: Option<Value>,
    drag: Option<usize>,
}

fn square() -> Value {
    json!([[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]])
}

/// Ready outlines to start drawing from.
fn outlines() -> [(&'static str, Value); 5] {
    let circle: Vec<[f64; 2]> = (0..16)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 16.0;
            [
                50.0 + (50.0 * a.cos()).round(),
                50.0 + (50.0 * a.sin()).round(),
            ]
        })
        .collect();
    [
        (t("Square"), square()),
        (t("Circle"), json!(circle)),
        (
            t("Diamond"),
            json!([[50, 0], [100, 50], [50, 100], [0, 50]]),
        ),
        (
            t("Shield"),
            json!([[0, 0], [100, 0], [100, 65], [50, 100], [0, 65]]),
        ),
        (
            t("Arrow"),
            json!([
                [50, 0],
                [100, 40],
                [80, 40],
                [80, 100],
                [20, 100],
                [20, 40],
                [0, 40]
            ]),
        ),
    ]
}

impl Studio {
    pub fn new(node: Map<String, Value>, name: String) -> Self {
        Self {
            node,
            name,
            sent: None,
            drag: None,
        }
    }

    /// A plain look that belongs to no preset.
    pub fn scratch(widget: &str) -> Self {
        let node = if widget == "mouse" {
            json!({ "widget": "mouse", "style": "base" })
        } else {
            json!({
                "widget": "keyboard", "style": "classic", "shape": "custom", "points": square(),
                "key_color": [40, 42, 48, 230], "outline_color": [200, 200, 210],
                "pressed_color": [90, 140, 255], "glow_size": 0.0, "corner_radius": 8.0,
            })
        };
        Self::new(node.as_object().cloned().unwrap_or_default(), String::new())
    }

    fn widget(&self) -> &'static str {
        if self.node.get("widget").and_then(Value::as_str) == Some("mouse") {
            "mouse"
        } else {
            "keyboard"
        }
    }
}

/// Draws the editor; false closes it.
pub(super) fn show(
    ui: &mut Ui,
    studio: &mut Studio,
    state: &mut StylesState,
    profile: &mut Value,
    specs: &[FieldSpec],
    look: &Value,
    commands: &mut Vec<Command>,
) -> bool {
    let widget = studio.widget();
    let mut open = true;
    ui.horizontal(|ui| {
        if ui.button(t("← Back to styles")).clicked() {
            open = false;
        }
        ui.add_space(S4);
        ui.add(
            egui::TextEdit::singleline(&mut studio.name)
                .hint_text(t("Name of your style"))
                .desired_width(220.0),
        );
        let name = studio.name.trim().to_owned();
        let problem = name_problem(&name);
        if ui
            .add_enabled(problem.is_none(), primary(t("Save style")))
            .on_disabled_hover_text(problem.unwrap_or_default())
            .clicked()
        {
            commands.push(Command::SaveStyle {
                name,
                node: Value::Object(studio.node.clone()),
            });
        }
        if ui.button(t("Use in this profile")).clicked() {
            apply(profile, widget, &studio.node, specs);
        }
    });
    ui.add_space(S3);

    let mut preview = card_profile(&Value::Object(studio.node.clone()));
    // Rendered large, not stretched, so edges stay crisp.
    preview["scale"] = json!(1.6);
    if studio.sent.as_ref() != Some(&preview) && state.render(PREVIEW, preview.clone(), commands) {
        studio.sent = Some(preview);
    }

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(SIDE + 120.0);
            stage(ui, state);
            ui.add_space(S3);
            if widget == "keyboard" {
                shape_editor(ui, studio);
            } else {
                drawing(ui, studio, commands);
            }
        });
        ui.add_space(S4);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(460.0));
            card(ui, "", |ui| {
                ui.spacing_mut().combo_width = 140.0;
                ui.spacing_mut().slider_width = 90.0;
                let specs = with_defaults(specs, look);
                form(ui, "studio", &specs, &mut studio.node, |_| None);
            });
        });
    });
    open
}

fn stage(ui: &mut Ui, state: &StylesState) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 240.0), Sense::hover());
    ui.painter().rect_filled(rect, R_CONTROL, STAGE);
    match state.cards.get(PREVIEW) {
        Some(Ok(texture)) => {
            let size = texture.size_vec2();
            let fit = ((width - S4) / size.x)
                .min((rect.height() - S4) / size.y)
                .min(1.0);
            egui::Image::new(texture)
                .paint_at(ui, egui::Rect::from_center_size(rect.center(), size * fit));
        }
        Some(Err(e)) => {
            ui.put(
                rect.shrink(S2),
                egui::Label::new(RichText::new(e).color(DANGER).size(SMALL)),
            );
        }
        None => {}
    }
}

fn points_of(node: &Map<String, Value>) -> Vec<[f32; 2]> {
    let read = |v: &Value| serde_json::from_value::<Vec<[f32; 2]>>(v.clone()).ok();
    node.get("points")
        .and_then(read)
        .filter(|p| p.len() >= 3)
        .or_else(|| read(&square()))
        .unwrap_or_default()
}

fn set_points(node: &mut Map<String, Value>, points: &[[f32; 2]]) {
    node.insert("shape".into(), "custom".into());
    node.insert("points".into(), json!(points));
}

/// Where a new corner at `p` goes: after the start of the closest side.
fn insert_at(points: &[[f32; 2]], p: [f32; 2]) -> usize {
    let distance = |i: usize| {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(f32::EPSILON);
        let t = t.clamp(0.0, 1.0);
        (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1])
    };
    (0..points.len())
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        .map_or(0, |i| i + 1)
}

fn shape_editor(ui: &mut Ui, studio: &mut Studio) {
    ui.label(semibold(t("Key shape"), super::BODY));
    ui.label(
        muted(t(
            "Drag a corner. Double-click adds one, right-click removes it. Wide keys stretch.",
        ))
        .size(SMALL),
    );
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        for (name, outline) in outlines() {
            if ui.button(name).clicked() {
                studio.node.insert("shape".into(), "custom".into());
                studio.node.insert("points".into(), outline);
            }
        }
    });
    ui.add_space(S2);
    let (area, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click_and_drag());
    let inner = area.shrink(16.0);
    let screen = |p: [f32; 2]| inner.min + vec2(p[0], p[1]) / 100.0 * inner.size();
    let percent = |p: Pos2| {
        let v = (p - inner.min) / inner.size() * 100.0;
        [v.x.clamp(0.0, 100.0).round(), v.y.clamp(0.0, 100.0).round()]
    };
    let mut points = points_of(&studio.node);
    let near = |points: &[[f32; 2]], p: Pos2| {
        (0..points.len())
            .filter(|i| screen(points[*i]).distance(p) <= REACH)
            .min_by(|a, b| {
                screen(points[*a])
                    .distance(p)
                    .total_cmp(&screen(points[*b]).distance(p))
            })
    };
    let pointer = response.interact_pointer_pos();
    let mut changed = false;
    if response.drag_started()
        && let Some(p) = ui.input(|i| i.pointer.press_origin())
    {
        studio.drag = near(&points, p);
    }
    if let (Some(i), Some(p)) = (studio.drag, pointer)
        && response.dragged()
        && i < points.len()
    {
        points[i] = percent(p);
        changed = true;
    }
    if response.drag_stopped() {
        studio.drag = None;
    }
    if response.double_clicked()
        && let Some(p) = pointer
        && near(&points, p).is_none()
        && points.len() < 64
    {
        let at = percent(p);
        points.insert(insert_at(&points, at), at);
        changed = true;
    }
    if response.secondary_clicked()
        && let Some(i) = pointer.and_then(|p| near(&points, p))
        && points.len() > 3
    {
        points.remove(i);
        changed = true;
    }
    if changed {
        set_points(&mut studio.node, &points);
    }

    let painter = ui.painter_at(area);
    painter.rect_filled(area, R_CONTROL, STAGE);
    for step in 0..=4 {
        let v = step as f32 * 25.0;
        let grid = Stroke::new(1.0, BORDER);
        painter.line_segment([screen([v, 0.0]), screen([v, 100.0])], grid);
        painter.line_segment([screen([0.0, v]), screen([100.0, v])], grid);
    }
    let corners: Vec<Pos2> = points.iter().map(|p| screen(*p)).collect();
    painter.add(egui::Shape::closed_line(
        corners.clone(),
        Stroke::new(2.0, TEXT),
    ));
    for (i, at) in corners.into_iter().enumerate() {
        let color = if studio.drag == Some(i) {
            ACCENT
        } else {
            Color32::WHITE
        };
        painter.circle(at, 5.0, color, Stroke::new(1.0, MUTED));
    }
}

fn drawing(ui: &mut Ui, studio: &mut Studio, commands: &mut Vec<Command>) {
    ui.label(semibold(t("Mouse drawing"), super::BODY));
    ui.label(
        muted(t(
            "Draw your own in any SVG editor: get the template, change it, load it back. \
             Keep the ids Mouse1–Mouse5, MouseScrollUp and MouseScrollDown.",
        ))
        .size(SMALL),
    );
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        if ui.button(t("Get the template")).clicked() {
            let base = studio.node.get("style").and_then(Value::as_str);
            commands.push(Command::ExportDrawing(base.unwrap_or("base").to_owned()));
        }
        if ui.button(t("Load SVG…")).clicked() {
            commands.push(Command::PickDrawing);
        }
        if studio.node.contains_key("svg") && ui.button(t("Back to the preset's")).clicked() {
            studio.node.remove("svg");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_corner_joins_the_closest_side() {
        let points = points_of(&Map::new());
        assert_eq!(insert_at(&points, [50.0, 2.0]), 1, "top");
        assert_eq!(insert_at(&points, [98.0, 50.0]), 2, "right");
        assert_eq!(insert_at(&points, [1.0, 50.0]), 4, "left, the closing side");
    }

    #[test]
    fn every_ready_outline_and_the_blank_start_render() {
        for (name, outline) in outlines() {
            let mut node = Studio::scratch("keyboard").node;
            node.insert("points".into(), outline);
            let text =
                crate::ui::host::json_to_toml("t", &card_profile(&Value::Object(node))).unwrap();
            let profile = crate::profile::Profile::parse(&text).unwrap();
            let resources = crate::widgets::Resources::load().unwrap();
            crate::scene::Scene::build(&profile, &resources)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"));
        }
    }
}
