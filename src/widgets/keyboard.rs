//! Keyboard widget: keys drawn in the chosen style, highlighted while held, fading on release.

use std::time::{Duration, Instant};

use tiny_skia::{
    BlendMode, Color, FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use super::{Canvas, StaticLayer, Widget};
use crate::input::{InputEvent, KeyCode};
use crate::profile::style::{KeyShape, KeyStyle, LabelPosition};
use crate::render::easing::ease_out;
use crate::render::glow::GlowSpec;
use crate::render::rounded_rect;
use crate::render::text::Font;

// Item and row sizes below are the classic look: 40 px keys inside a 2 px border, 4 px apart.
const PADDING: f32 = 10.0; // also room for the glow
const FONT_PX: f32 = 20.0;
const TEXT_EMBOLDEN: f32 = 0.6; // device px
const RELEASE_FADE: Duration = Duration::from_millis(500);
const GLOW_SPREAD: f32 = 3.0;
const BOLD: f32 = 0.9;

/// Maps the classic item sizes onto the style's key size, gap and border.
struct Geometry {
    /// Classic key pitch (48 px) to the styled one.
    k: f32,
    gap: f32,
    /// Vertical space between rows; classic rows are 49 px apart.
    row_gap: f32,
    border: f32,
    padding: f32,
    font_scale: f32,
}

impl Geometry {
    fn new(style: &KeyStyle) -> Self {
        let k = (style.key_size + style.key_gap) / 48.0;
        Self {
            k,
            gap: style.key_gap,
            row_gap: 49.0 * k - style.key_size,
            border: style.border_width,
            padding: PADDING.max(style.glow_size + 2.0),
            font_scale: style.font_size / FONT_PX,
        }
    }

    fn advance(&self, item: &Item) -> f32 {
        (item.w + 8.0) * self.k
    }

    /// Border box size.
    fn size(&self, item: &Item) -> (f32, f32) {
        (
            self.advance(item) - self.gap,
            (item.h + 9.0) * self.k - self.row_gap,
        )
    }

    /// Height of the label line inside the border.
    fn line(&self, item: &Item) -> f32 {
        ((item.line + 9.0) * self.k - self.row_gap - 2.0 * self.border).max(1.0)
    }

    fn pitch(&self, row: &Row) -> f32 {
        (row.height + row.gap_after) * self.k
    }
}

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyboardOptions {
    #[serde(default)]
    pub preset: Preset,
    /// Keys not to show, by key name: `KeyW`, `Digit1`, `ShiftLeft`, `Space`, `Numpad7`, ...
    #[serde(default)]
    #[schemars(extend("format" = "key-list"))]
    pub hidden_keys: Vec<String>,
    /// What hidden keys leave behind.
    #[serde(default)]
    pub hide_mode: HideMode,
    /// Per-key moves in logical px, set by the layout editor: `{ KeyW = [dx, dy] }`.
    #[serde(default)]
    #[schemars(skip)]
    pub key_offsets: std::collections::BTreeMap<String, [f32; 2]>,
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    serde::Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum HideMode {
    /// Shown keys stay where they are; the widget shrinks to fit them.
    #[default]
    Crop,
    /// The widget keeps the whole keyboard's size; hidden keys leave holes.
    Keep,
    /// Shown keys slide left to close the holes; empty rows are removed.
    Collapse,
}

#[derive(
    Debug, Default, Clone, Copy, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// Left-hand gaming cluster.
    #[default]
    Default,
    /// Full layout with navigation block and numpad.
    Full,
}

/// One key in a row; sizes without the border, which is added on top.
#[derive(Clone, Copy)]
struct Item {
    key: Option<(KeyCode, &'static str)>,
    w: f32,
    h: f32,
    /// Line height: the label is centered in the first line, even on tall keys.
    line: f32,
    font: f32,
}

impl Item {
    const fn w(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
    /// `div.small-button` (F-row).
    const fn small(mut self) -> Self {
        self.h = 30.0;
        self.line = 30.0;
        self
    }
    /// `div.multirow-button` (numpad + / Enter).
    const fn tall(mut self) -> Self {
        self.h = 89.0;
        self
    }
    /// `div.smaller-font`.
    const fn smaller(mut self) -> Self {
        self.font = 18.0;
        self
    }
}

const fn k(code: KeyCode, label: &'static str) -> Item {
    Item {
        key: Some((code, label)),
        w: 40.0,
        h: 40.0,
        line: 40.0,
        font: FONT_PX,
    }
}

/// `div.white-space`.
const fn gap(w: f32) -> Item {
    Item {
        key: None,
        w,
        h: 0.0,
        line: 0.0,
        font: FONT_PX,
    }
}

const BLANK: Item = gap(40.0);

struct Row {
    /// Outer row pitch (`div.buttons` is fixed at 44px; taller keys overflow down).
    height: f32,
    gap_after: f32,
    items: &'static [Item],
}

use KeyCode as C;

const DEFAULT_LAYOUT: &[Row] = &[
    Row {
        height: 34.0,
        gap_after: 15.0,
        items: &[k(C::Escape, "Esc").small(), BLANK, k(C::F1, "F1").small()],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Backquote, "~"),
            k(C::Digit1, "1"),
            k(C::Digit2, "2"),
            k(C::Digit3, "3"),
            k(C::Digit4, "4"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Tab, "Tab").w(60.0),
            k(C::KeyQ, "Q"),
            k(C::KeyW, "W"),
            k(C::KeyE, "E"),
            k(C::KeyR, "R"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::CapsLock, "Caps").w(70.0),
            k(C::KeyA, "A"),
            k(C::KeyS, "S"),
            k(C::KeyD, "D"),
            k(C::KeyF, "F"),
            k(C::KeyG, "G"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::ShiftLeft, "Shift").w(90.0),
            k(C::KeyZ, "Z"),
            k(C::KeyX, "X"),
            k(C::KeyC, "C"),
            k(C::KeyV, "V"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 0.0,
        items: &[
            k(C::ControlLeft, "Ctrl").w(60.0),
            BLANK,
            k(C::AltLeft, "Alt").w(60.0),
            k(C::Space, "Space").w(280.0),
        ],
    },
];

const FULL_LAYOUT: &[Row] = &[
    Row {
        height: 34.0,
        gap_after: 15.0,
        items: &[
            k(C::Escape, "Esc").small(),
            gap(20.0),
            k(C::F1, "F1").small(),
            k(C::F2, "F2").small(),
            k(C::F3, "F3").small(),
            k(C::F4, "F4").small(),
            gap(12.0),
            k(C::F5, "F5").small(),
            k(C::F6, "F6").small(),
            k(C::F7, "F7").small(),
            k(C::F8, "F8").small(),
            gap(12.0),
            k(C::F9, "F9").small(),
            k(C::F10, "F10").small(),
            k(C::F11, "F11").small(),
            k(C::F12, "F12").small(),
            BLANK,
            k(C::PrintScreen, "PtSn").small(),
            k(C::ScrollLock, "ScLk").small(),
            k(C::Pause, "⏸").small(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Backquote, "~"),
            k(C::Digit1, "1"),
            k(C::Digit2, "2"),
            k(C::Digit3, "3"),
            k(C::Digit4, "4"),
            k(C::Digit5, "5"),
            k(C::Digit6, "6"),
            k(C::Digit7, "7"),
            k(C::Digit8, "8"),
            k(C::Digit9, "9"),
            k(C::Digit0, "0"),
            k(C::Minus, "-"),
            k(C::Equal, "="),
            k(C::Backspace, "⌫").w(60.0),
            BLANK,
            k(C::Insert, "Ins"),
            k(C::Home, "Hm"),
            k(C::PageUp, "PgUp").smaller(),
            BLANK,
            k(C::NumLock, "NLk"),
            k(C::NumpadDivide, "/"),
            k(C::NumpadMultiply, "*"),
            k(C::NumpadSubtract, "-"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Tab, "Tab").w(60.0),
            k(C::KeyQ, "Q"),
            k(C::KeyW, "W"),
            k(C::KeyE, "E"),
            k(C::KeyR, "R"),
            k(C::KeyT, "T"),
            k(C::KeyY, "Y"),
            k(C::KeyU, "U"),
            k(C::KeyI, "I"),
            k(C::KeyO, "O"),
            k(C::KeyP, "P"),
            k(C::BracketLeft, "["),
            k(C::BracketRight, "]"),
            k(C::Backslash, "\\"),
            BLANK,
            k(C::Delete, "Del"),
            k(C::End, "End"),
            k(C::PageDown, "PgDn").smaller(),
            BLANK,
            k(C::Numpad7, "7"),
            k(C::Numpad8, "8"),
            k(C::Numpad9, "9"),
            k(C::NumpadAdd, "+").tall(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::CapsLock, "Caps").w(70.0),
            k(C::KeyA, "A"),
            k(C::KeyS, "S"),
            k(C::KeyD, "D"),
            k(C::KeyF, "F"),
            k(C::KeyG, "G"),
            k(C::KeyH, "H"),
            k(C::KeyJ, "J"),
            k(C::KeyK, "K"),
            k(C::KeyL, "L"),
            k(C::Semicolon, ";"),
            k(C::Quote, "'"),
            k(C::Enter, "Enter").w(78.0),
            BLANK,
            BLANK,
            BLANK,
            BLANK,
            BLANK,
            k(C::Numpad4, "4"),
            k(C::Numpad5, "5"),
            k(C::Numpad6, "6"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::ShiftLeft, "Shift").w(90.0),
            k(C::KeyZ, "Z"),
            k(C::KeyX, "X"),
            k(C::KeyC, "C"),
            k(C::KeyV, "V"),
            k(C::KeyB, "B"),
            k(C::KeyN, "N"),
            k(C::KeyM, "M"),
            k(C::Comma, ","),
            k(C::Period, "."),
            k(C::Slash, "/"),
            k(C::ShiftRight, "Shift").w(106.0),
            BLANK,
            BLANK,
            k(C::ArrowUp, "↑"),
            BLANK,
            BLANK,
            k(C::Numpad1, "1"),
            k(C::Numpad2, "2"),
            k(C::Numpad3, "3"),
            k(C::NumpadEnter, "⏎").tall(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 0.0,
        items: &[
            k(C::ControlLeft, "Ctrl").w(60.0),
            BLANK,
            k(C::AltLeft, "Alt").w(60.0),
            k(C::Space, "Space").w(280.0),
            k(C::AltRight, "Alt").w(60.0),
            gap(76.0),
            k(C::ControlRight, "Ctrl").w(60.0),
            BLANK,
            k(C::ArrowLeft, "←"),
            k(C::ArrowDown, "↓"),
            k(C::ArrowRight, "→"),
            BLANK,
            k(C::Numpad0, "0").w(88.0),
            k(C::NumpadDecimal, "."),
        ],
    },
];

#[derive(Clone, Copy)]
enum KeyState {
    Idle,
    Held,
    Released(Instant),
}

/// Paths of one key in one position.
struct Look {
    face: Path,
    /// Stroked, or filled for underline keys.
    border: Option<Path>,
    gloss: Option<Path>,
    label: Option<Path>,
}

struct Key {
    code: KeyCode,
    /// Box with the 3D side, logical px relative to the widget.
    rect: (f32, f32, f32, f32),
    side: Option<Path>,
    rest: Look,
    /// Redrawn look while held, for styles that change more than the face color.
    held: Option<Look>,
    state: KeyState,
}

pub struct KeyboardWidget {
    keys: Vec<Key>,
    size: (f32, f32),
    style: KeyStyle,
    /// Borders and labels never change; stroking 100 keys every frame was the main cost.
    outlines: StaticLayer,
    /// Faces, sides and idle glow at rest, under the highlights; only when the style has them.
    rest: Option<StaticLayer>,
}

impl Preset {
    fn layout(self) -> &'static [Row] {
        match self {
            Preset::Default => DEFAULT_LAYOUT,
            Preset::Full => FULL_LAYOUT,
        }
    }
}

/// A key placed in the layout (logical px, border box).
struct Placed {
    code: KeyCode,
    label: &'static str,
    item: &'static Item,
    at: (f32, f32),
}

/// Lays out `layout` without the `hidden` keys; returns the keys and the full-keyboard size.
fn place(
    layout: &'static [Row],
    hidden: &[KeyCode],
    collapse: bool,
    geo: &Geometry,
) -> (Vec<Placed>, (f32, f32)) {
    let mut placed = Vec::new();
    let (mut width, mut bottom): (f32, f32) = (0.0, 0.0);
    let mut y = geo.padding;

    for row in layout {
        let mut x = geo.padding;
        let mut shown_in_row = false;
        for item in row.items {
            let advance = geo.advance(item);
            match item.key {
                Some((code, label)) if !hidden.contains(&code) => {
                    bottom = bottom.max(y + geo.size(item).1);
                    placed.push(Placed {
                        code,
                        label,
                        item,
                        at: (x, y),
                    });
                    shown_in_row = true;
                    x += advance;
                }
                // Collapse: hidden keys and the spacers before the first shown key take no room.
                Some(_) | None if collapse && (item.key.is_some() || !shown_in_row) => {}
                _ => x += advance,
            }
        }
        width = width.max(x - geo.gap);
        if shown_in_row || !collapse {
            y += geo.pitch(row);
        }
    }
    (placed, (width + geo.padding, bottom.max(y) + geo.padding))
}

/// Every key name `hidden_keys` accepts (both presets), e.g. `KeyW`.
fn key_by_name(name: &str) -> Option<KeyCode> {
    FULL_LAYOUT
        .iter()
        .flat_map(|row| row.items)
        .filter_map(|item| item.key)
        .map(|(code, _)| code)
        .find(|code| format!("{code:?}") == name)
}

/// Key positions of a preset for the key picker (logical px).
pub struct KeyLayout {
    pub size: [f32; 2],
    pub keys: Vec<KeyInfo>,
}

pub struct KeyInfo {
    /// `hidden_keys` name, e.g. `KeyW`.
    pub name: String,
    pub label: String,
    /// x, y, width, height.
    pub rect: [f32; 4],
}

pub fn layout_info(preset: Preset) -> KeyLayout {
    let geo = Geometry::new(&KeyStyle::default());
    let (placed, (w, h)) = place(preset.layout(), &[], false, &geo);
    let keys = placed
        .iter()
        .map(|p| {
            let (w, h) = geo.size(p.item);
            KeyInfo {
                name: format!("{:?}", p.code),
                label: p.label.to_owned(),
                rect: [p.at.0, p.at.1, w, h],
            }
        })
        .collect();
    KeyLayout { size: [w, h], keys }
}

impl KeyboardWidget {
    pub fn new(font: &Font, style: &KeyStyle, options: KeyboardOptions) -> anyhow::Result<Self> {
        let hidden = options
            .hidden_keys
            .iter()
            .map(|name| {
                key_by_name(name).ok_or_else(|| {
                    anyhow::anyhow!(
                        "unknown key {name:?} in hidden_keys (names look like KeyW, Digit1, ShiftLeft, Space, Numpad7)"
                    )
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let mode = options.hide_mode;
        let geo = Geometry::new(style);
        let (mut placed, mut size) = place(
            options.preset.layout(),
            &hidden,
            mode == HideMode::Collapse,
            &geo,
        );
        anyhow::ensure!(!placed.is_empty(), "hidden_keys hides every key");

        // Crop (and collapse): move the shown keys to the corner and fit the box to them.
        if mode != HideMode::Keep && !hidden.is_empty() {
            let left = placed.iter().map(|p| p.at.0).fold(f32::MAX, f32::min);
            let top = placed.iter().map(|p| p.at.1).fold(f32::MAX, f32::min);
            let (mut right, mut bottom) = (0.0f32, 0.0f32);
            for p in &mut placed {
                p.at = (p.at.0 - left + geo.padding, p.at.1 - top + geo.padding);
                let (w, h) = geo.size(p.item);
                right = right.max(p.at.0 + w);
                bottom = bottom.max(p.at.1 + h);
            }
            size = (right + geo.padding, bottom + geo.padding);
        }

        for (name, [dx, dy]) in &options.key_offsets {
            let code = key_by_name(name).ok_or_else(|| {
                anyhow::anyhow!(
                    "unknown key {name:?} in key_offsets (names look like KeyW, Digit1)"
                )
            })?;
            for p in placed.iter_mut().filter(|p| p.code == code) {
                p.at = ((p.at.0 + dx).max(0.0), (p.at.1 + dy).max(0.0));
                let (w, h) = geo.size(p.item);
                size = (
                    size.0.max(p.at.0 + w + geo.padding),
                    size.1.max(p.at.1 + h + geo.padding),
                );
            }
        }

        let keys = placed
            .iter()
            .filter_map(|p| build_key(font, style, &geo, p))
            .collect();
        let rest_glow = style.idle_glow > 0.0 && glow_spec(style).is_some();
        let edge = style.depth > 0.0 && style.edge_color.visible();
        Ok(Self {
            keys,
            size,
            style: style.clone(),
            outlines: StaticLayer::default(),
            rest: (style.key_color.visible() || edge || rest_glow).then(StaticLayer::default),
        })
    }
}

fn build_key(font: &Font, style: &KeyStyle, geo: &Geometry, p: &Placed) -> Option<Key> {
    let (x, y) = p.at;
    let (w, h) = geo.size(p.item);
    let d = style.depth;
    let redraw = d > 0.0
        || style.pressed_label_color != style.label_color
        || style.pressed_outline_color != style.outline_color;
    Some(Key {
        code: p.code,
        rect: (x, y, w, h),
        side: (d > 0.0)
            .then(|| shape(style.shape, x, y + d, w, h - d, style.corner_radius))
            .flatten(),
        rest: look(font, style, geo, p, 0.0)?,
        held: if redraw {
            Some(look(font, style, geo, p, d)?)
        } else {
            None
        },
        state: KeyState::Idle,
    })
}

/// The key's face, border, shine and label, `dy` lower than at rest.
fn look(font: &Font, style: &KeyStyle, geo: &Geometry, p: &Placed, dy: f32) -> Option<Look> {
    let (x, y) = (p.at.0, p.at.1 + dy);
    let (w, h) = geo.size(p.item);
    let h = h - style.depth;
    let (b, r) = (geo.border, style.corner_radius);
    // The border belongs inside the box; tiny-skia strokes centered on the path.
    let half = b / 2.0;
    let border = match style.shape {
        _ if b <= 0.0 => None,
        KeyShape::Underline => Rect::from_xywh(x, y + h - b, w, b).map(PathBuilder::from_rect),
        s => shape(s, x + half, y + half, w - b, h - b, (r - half).max(0.0)),
    };
    let gloss = (style.gloss > 0.0)
        .then(|| {
            shape(
                style.shape,
                x + b,
                y + b,
                w - 2.0 * b,
                (h - 2.0 * b) * 0.45,
                (r - b).max(0.0),
            )
        })
        .flatten();
    let px = p.item.font * geo.font_scale;
    let label = match style.label_position {
        LabelPosition::Center => font.text_path(
            p.label,
            px,
            x + b,
            y + b,
            w - 2.0 * b,
            geo.line(p.item).min(h - 2.0 * b),
        ),
        LabelPosition::Corner => {
            let inset = b + 4.0 * geo.k;
            let room = w - 2.0 * inset;
            let px = px * 0.8;
            let width = font.width(p.label, px);
            let px = if width > room && width > 0.0 {
                px * room / width
            } else {
                px
            };
            font.line_path(p.label, px, x + inset, y + inset + font.metrics(px).0)
        }
    };
    Some(Look {
        face: shape(style.shape, x, y, w, h, r)?,
        border,
        gloss,
        label,
    })
}

fn shape(shape: KeyShape, x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    match shape {
        KeyShape::Rounded | KeyShape::Underline => rounded_rect(x, y, w, h, r),
        KeyShape::Chamfer => {
            let c = r.min(w / 2.0).min(h / 2.0);
            let mut pb = PathBuilder::new();
            pb.move_to(x + c, y);
            for (px, py) in [
                (x + w - c, y),
                (x + w, y + c),
                (x + w, y + h - c),
                (x + w - c, y + h),
                (x + c, y + h),
                (x, y + h - c),
                (x, y + c),
            ] {
                pb.line_to(px, py);
            }
            pb.close();
            pb.finish()
        }
    }
}

fn glow_spec(style: &KeyStyle) -> Option<GlowSpec> {
    (style.glow_size > 0.0 && style.glow_color.visible()).then(|| GlowSpec {
        blur: style.glow_size,
        spread: GLOW_SPREAD,
        rgb: style.glow_color.rgb3(),
        opacity: style.glow_color.alpha(),
    })
}

/// Border, shine and label of `look` on the base layer.
fn draw_lines(
    layer: &mut Pixmap,
    style: &KeyStyle,
    look: &Look,
    ts: Transform,
    s: f32,
    held: bool,
) {
    let (outline, text) = if held {
        (style.pressed_outline_color, style.pressed_label_color)
    } else {
        (style.outline_color, style.label_color)
    };
    if let Some(border) = &look.border {
        if style.shape == KeyShape::Underline {
            layer.fill_path(
                border,
                &paint(outline.color(1.0)),
                FillRule::Winding,
                ts,
                None,
            );
        } else {
            // Borders snap to whole device pixels.
            let stroke = Stroke {
                width: (style.border_width * s).floor().max(1.0) / s,
                ..Default::default()
            };
            layer.stroke_path(border, &paint(outline.color(1.0)), &stroke, ts, None);
        }
    }
    if let Some(gloss) = &look.gloss {
        let shine = Color::from_rgba(1.0, 1.0, 1.0, style.gloss).unwrap_or(Color::TRANSPARENT);
        layer.fill_path(gloss, &paint(shine), FillRule::Winding, ts, None);
    }
    if let Some(label) = &look.label {
        // Light-on-dark DirectWrite text looks heavier than plain AA; a hairline stroke matches it.
        let text_stroke = Stroke {
            width: TEXT_EMBOLDEN / s + if style.bold { BOLD } else { 0.0 },
            ..Default::default()
        };
        let text = paint(text.color(1.0));
        layer.fill_path(label, &text, FillRule::Winding, ts, None);
        layer.stroke_path(label, &text, &text_stroke, ts, None);
    }
}

impl Widget for KeyboardWidget {
    fn size(&self) -> (f32, f32) {
        self.size
    }

    fn parts(&self) -> Vec<(String, [f32; 4])> {
        let rect = |k: &Key| [k.rect.0, k.rect.1, k.rect.2, k.rect.3];
        self.keys
            .iter()
            .map(|k| (format!("{:?}", k.code), rect(k)))
            .collect()
    }

    fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        let InputEvent::Key { key, pressed } = *event else {
            return false;
        };
        let Some(k) = self.keys.iter_mut().find(|k| k.code == key) else {
            return false;
        };
        k.state = match (pressed, k.state) {
            (true, _) => KeyState::Held,
            (false, KeyState::Held) => KeyState::Released(now),
            (false, state) => state,
        };
        true
    }

    fn reset(&mut self) {
        for key in &mut self.keys {
            key.state = KeyState::Idle;
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.keys.iter().any(|k| {
            matches!(k.state, KeyState::Released(t) if now.saturating_duration_since(t) < RELEASE_FADE)
        })
    }

    fn draw(&self, canvas: &mut Canvas, origin: (f32, f32), now: Instant) {
        let s = canvas.scale;
        let ts = Transform::from_row(s, 0.0, 0.0, s, origin.0 * s, origin.1 * s);
        let style = &self.style;
        let glow = glow_spec(style);
        let r = style.corner_radius;
        let face_h = |key: &Key| key.rect.3 - style.depth;

        if let Some(rest) = &self.rest {
            let (layer, cache) = canvas.highlight_and_glow();
            rest.blit(layer, self.size, origin, s, |layer, ts| {
                if let Some(spec) = glow.filter(|_| style.idle_glow > 0.0) {
                    let spec = GlowSpec {
                        opacity: spec.opacity * style.idle_glow,
                        ..spec
                    };
                    let (dx, dy) = (ts.tx / s, ts.ty / s);
                    for key in &self.keys {
                        let (x, y, w, _) = key.rect;
                        cache.draw(layer, x + dx, y + dy, w, face_h(key), r, spec, s);
                    }
                }
                let (edge, face) = (
                    paint(style.edge_color.color(1.0)),
                    paint(style.key_color.color(1.0)),
                );
                for key in &self.keys {
                    if let Some(side) = &key.side {
                        layer.fill_path(side, &edge, FillRule::Winding, ts, None);
                    }
                    layer.fill_path(&key.rest.face, &face, FillRule::Winding, ts, None);
                }
            });
        }

        // Pressed faces and glows next, then the cached outlines on top.
        for key in &self.keys {
            let background = match key.state {
                KeyState::Idle => None,
                KeyState::Held => {
                    if let Some(spec) = glow {
                        let (x, y, w, _) = key.rect;
                        let dy = if key.held.is_some() { style.depth } else { 0.0 };
                        let (layer, cache) = canvas.highlight_and_glow();
                        cache.draw(
                            layer,
                            origin.0 + x,
                            origin.1 + y + dy,
                            w,
                            face_h(key),
                            r,
                            spec,
                            s,
                        );
                    }
                    key.held.is_none().then(|| style.pressed_color.color(1.0))
                }
                KeyState::Released(t) => {
                    let progress =
                        now.saturating_duration_since(t).as_secs_f32() / RELEASE_FADE.as_secs_f32();
                    (progress < 1.0).then(|| style.released_color.color(1.0 - ease_out(progress)))
                }
            };
            if let Some(color) = background {
                canvas.highlight().fill_path(
                    &key.rest.face,
                    &paint(color),
                    FillRule::Winding,
                    ts,
                    None,
                );
            }
        }

        self.outlines
            .blit(canvas.pixmap, self.size, origin, s, |layer, ts| {
                for key in &self.keys {
                    draw_lines(layer, style, &key.rest, ts, s, false);
                }
            });

        // Held keys that change shape: wipe the rest look and draw the pressed one.
        for key in &self.keys {
            let (KeyState::Held, Some(held)) = (key.state, &key.held) else {
                continue;
            };
            let (x, y, w, h) = key.rect;
            let (left, top) = (((origin.0 + x) * s).floor(), ((origin.1 + y) * s).floor());
            let (right, bottom) = (
                ((origin.0 + x + w) * s).ceil(),
                ((origin.1 + y + h) * s).ceil(),
            );
            if let Some(area) = Rect::from_ltrb(left, top, right, bottom) {
                let clear = Paint {
                    blend_mode: BlendMode::Clear,
                    ..Paint::default()
                };
                if let Some(layer) = canvas.highlight.as_deref_mut() {
                    layer.fill_rect(area, &clear, Transform::identity(), None);
                }
                canvas
                    .pixmap
                    .fill_rect(area, &clear, Transform::identity(), None);
            }
            if let Some(spec) = glow {
                let (layer, cache) = canvas.highlight_and_glow();
                let dy = style.depth;
                cache.draw(
                    layer,
                    origin.0 + x,
                    origin.1 + y + dy,
                    w,
                    face_h(key),
                    r,
                    spec,
                    s,
                );
            }
            let face = paint(style.pressed_color.color(1.0));
            canvas
                .highlight()
                .fill_path(&held.face, &face, FillRule::Winding, ts, None);
            draw_lines(canvas.pixmap, style, held, ts, s, true);
        }
    }
}

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::style::{KeyboardStyle, Preset as _};
    use crate::widgets::snapshot::render_snapshot;

    fn press(key: KeyCode, pressed: bool) -> InputEvent {
        InputEvent::Key { key, pressed }
    }

    fn font() -> Font {
        Font::load_system(&["calibri.ttf", "seguisym.ttf", "segoeui.ttf", "arial.ttf"]).unwrap()
    }

    /// Renders snapshots to look at: `cargo test snapshot -- --ignored`.
    #[test]
    #[ignore = "writes target/snapshots/*.png"]
    fn snapshot() {
        let res = crate::widgets::Resources::load().unwrap();
        let themes = KeyboardStyle::ALL
            .iter()
            .map(|t| (Preset::Default, format!("keyboard-style-{t:?}"), t.look()));
        for (preset, name, style) in [
            (Preset::Default, "keyboard".to_owned(), KeyStyle::default()),
            (
                Preset::Full,
                "keyboard-full".to_owned(),
                KeyStyle::default(),
            ),
        ]
        .into_iter()
        .chain(themes)
        {
            let mut widget = KeyboardWidget::new(
                &res.font(style.font).unwrap(),
                &style,
                KeyboardOptions {
                    preset,
                    ..Default::default()
                },
            )
            .unwrap();
            let now = Instant::now();
            widget.on_input(&press(KeyCode::KeyW, true), now);
            widget.on_input(&press(KeyCode::NumpadEnter, true), now);
            widget.on_input(&press(KeyCode::KeyA, true), now);
            widget.on_input(
                &press(KeyCode::KeyA, false),
                now - Duration::from_millis(150),
            );
            render_snapshot(&mut widget, &name, now);
        }
    }

    #[test]
    fn full_preset_layout() {
        let widget =
            KeyboardWidget::new(&font(), &KeyStyle::default(), full(&[], HideMode::Crop)).unwrap();
        assert_eq!(widget.keys.len(), 101, "every key of the full layout");
        let enter = widget
            .keys
            .iter()
            .find(|k| k.code == KeyCode::NumpadEnter)
            .unwrap();
        assert_eq!(enter.rect.3, 93.0, "tall key spans two rows");
        assert!(
            widget.keys.iter().all(|k| k.rest.label.is_some()),
            "every label has glyphs"
        );
    }

    #[test]
    fn big_labels_stay_inside_keys() {
        for position in [LabelPosition::Center, LabelPosition::Corner] {
            let style = KeyStyle {
                font_size: 40.0,
                label_position: position,
                ..KeyStyle::default()
            };
            let widget = KeyboardWidget::new(&font(), &style, full(&[], HideMode::Crop)).unwrap();
            for key in &widget.keys {
                let label = key.rest.label.as_ref().unwrap().bounds();
                let face = key.rest.face.bounds();
                assert!(
                    label.left() >= face.left() && label.right() <= face.right(),
                    "{:?} label overflows with {position:?}",
                    key.code
                );
            }
        }
    }

    #[test]
    fn release_fades_then_stops() {
        let mut widget =
            KeyboardWidget::new(&font(), &KeyStyle::default(), KeyboardOptions::default()).unwrap();
        let t0 = Instant::now();
        assert!(widget.on_input(&press(KeyCode::KeyW, true), t0));
        assert!(!widget.is_animating(t0), "held key is static");
        widget.on_input(&press(KeyCode::KeyW, false), t0);
        assert!(widget.is_animating(t0 + Duration::from_millis(100)));
        assert!(!widget.is_animating(t0 + RELEASE_FADE));
    }

    #[test]
    fn reset_clears_held_and_fading_keys() {
        let mut widget =
            KeyboardWidget::new(&font(), &KeyStyle::default(), KeyboardOptions::default()).unwrap();
        let t0 = Instant::now();
        widget.on_input(&press(KeyCode::KeyW, true), t0);
        widget.on_input(&press(KeyCode::KeyA, true), t0);
        widget.on_input(&press(KeyCode::KeyA, false), t0);
        widget.reset();
        assert!(!widget.is_animating(t0));
        assert!(
            widget
                .keys
                .iter()
                .all(|k| matches!(k.state, KeyState::Idle))
        );
    }

    fn full(hidden: &[&str], hide_mode: HideMode) -> KeyboardOptions {
        KeyboardOptions {
            preset: Preset::Full,
            hidden_keys: hidden.iter().map(|s| s.to_string()).collect(),
            hide_mode,
            ..Default::default()
        }
    }

    fn rect_of(widget: &KeyboardWidget, code: KeyCode) -> (f32, f32, f32, f32) {
        widget.keys.iter().find(|k| k.code == code).unwrap().rect
    }

    #[test]
    fn hidden_keys_by_mode() {
        let all =
            KeyboardWidget::new(&font(), &KeyStyle::default(), full(&[], HideMode::Crop)).unwrap();
        let wasd = ["KeyW", "KeyA", "KeyS", "KeyD"];
        let others: Vec<&str> = all
            .keys
            .iter()
            .map(|k| format!("{:?}", k.code))
            .filter(|n| !wasd.contains(&n.as_str()))
            .map(|n| &*n.leak())
            .collect();

        let keep =
            KeyboardWidget::new(&font(), &KeyStyle::default(), full(&others, HideMode::Keep))
                .unwrap();
        assert_eq!(keep.keys.len(), 4);
        assert_eq!(keep.size, all.size, "keep: full size");
        assert_eq!(rect_of(&keep, KeyCode::KeyW), rect_of(&all, KeyCode::KeyW));

        let crop =
            KeyboardWidget::new(&font(), &KeyStyle::default(), full(&others, HideMode::Crop))
                .unwrap();
        let (a, w) = (rect_of(&crop, KeyCode::KeyA), rect_of(&crop, KeyCode::KeyW));
        assert_eq!(
            (a.0, w.1),
            (PADDING, PADDING),
            "crop: shown keys moved to the corner"
        );
        assert!(w.0 > a.0, "crop keeps the stagger: W sits right of A");
        assert!(crop.size.0 < all.size.0 / 3.0 && crop.size.1 < all.size.1 / 2.0);

        let collapse = KeyboardWidget::new(
            &font(),
            &KeyStyle::default(),
            full(&others, HideMode::Collapse),
        )
        .unwrap();
        let (a, w) = (
            rect_of(&collapse, KeyCode::KeyA),
            rect_of(&collapse, KeyCode::KeyW),
        );
        assert_eq!(a.0, w.0, "collapse: both rows start at the left edge");
        assert_eq!(a.1 - w.1, 49.0, "collapse: empty rows removed");
    }

    #[test]
    fn hidden_key_names_are_checked() {
        let err = KeyboardWidget::new(
            &font(),
            &KeyStyle::default(),
            full(&["KeyWW"], HideMode::Crop),
        )
        .err()
        .unwrap();
        assert!(err.to_string().contains("KeyWW"));
        // Full-layout names are fine on the small preset too (ignored there).
        let small = KeyboardOptions {
            hidden_keys: vec!["Numpad7".into()],
            ..Default::default()
        };
        assert!(KeyboardWidget::new(&font(), &KeyStyle::default(), small).is_ok());
        let everything: Vec<String> =
            KeyboardWidget::new(&font(), &KeyStyle::default(), KeyboardOptions::default())
                .unwrap()
                .keys
                .iter()
                .map(|k| format!("{:?}", k.code))
                .collect();
        let none_left = KeyboardOptions {
            hidden_keys: everything,
            ..Default::default()
        };
        assert!(KeyboardWidget::new(&font(), &KeyStyle::default(), none_left).is_err());
    }

    #[test]
    fn layout_info_lists_every_key() {
        let info = layout_info(Preset::Default);
        assert_eq!(info.keys.len(), 26);
        assert_eq!(info.keys[0].name, "Escape");
        assert_eq!(info.keys[0].label, "Esc");
    }

    #[test]
    fn unknown_key_is_ignored() {
        let mut widget =
            KeyboardWidget::new(&font(), &KeyStyle::default(), KeyboardOptions::default()).unwrap();
        assert!(!widget.on_input(&press(KeyCode::F12, true), Instant::now()));
    }
}
