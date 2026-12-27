//! Visual styles of the keyboard and the mouse: a built-in preset picked by `style = "..."`
//! in the widget's table, with any of the preset's options overridden next to it.

use std::borrow::Cow;
use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tiny_skia::Color;

/// sRGB color with alpha, written as `[r, g, b]` or `[r, g, b, a]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u8>", into = "Vec<u8>")]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b, 255])
    }

    pub fn rgb3(self) -> [u8; 3] {
        [self.0[0], self.0[1], self.0[2]]
    }

    pub fn alpha(self) -> f32 {
        self.0[3] as f32 / 255.0
    }

    pub fn visible(self) -> bool {
        self.0[3] > 0
    }

    /// The color with its alpha multiplied by `fade`.
    pub fn color(self, fade: f32) -> Color {
        let [r, g, b, _] = self.0;
        Color::from_rgba(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            (self.alpha() * fade).clamp(0.0, 1.0),
        )
        .unwrap_or(Color::TRANSPARENT)
    }
}

impl TryFrom<Vec<u8>> for Rgba {
    type Error = String;
    fn try_from(v: Vec<u8>) -> Result<Self, String> {
        match v[..] {
            [r, g, b] => Ok(Self([r, g, b, 255])),
            [r, g, b, a] => Ok(Self([r, g, b, a])),
            _ => Err(format!(
                "a color is [r, g, b] or [r, g, b, a], got {} numbers",
                v.len()
            )),
        }
    }
}

impl From<Rgba> for Vec<u8> {
    fn from(c: Rgba) -> Self {
        if c.0[3] == 255 {
            c.0[..3].to_vec()
        } else {
            c.0.to_vec()
        }
    }
}

impl schemars::JsonSchema for Rgba {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        "Rgba".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "array",
            "items": { "type": "integer", "minimum": 0, "maximum": 255 },
            "minItems": 3,
            "maxItems": 4,
            "format": "rgba"
        })
    }
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    #[default]
    Calibri,
    SegoeUi,
    Arial,
    Verdana,
    Tahoma,
    Trebuchet,
    Bahnschrift,
    Consolas,
    Georgia,
}

impl FontChoice {
    /// Font files to try, the first one found draws the text and the rest fill in missing glyphs.
    pub fn files(self) -> [&'static str; 5] {
        let file = match self {
            Self::Calibri => "calibri.ttf",
            Self::SegoeUi => "segoeui.ttf",
            Self::Arial => "arial.ttf",
            Self::Verdana => "verdana.ttf",
            Self::Tahoma => "tahoma.ttf",
            Self::Trebuchet => "trebuc.ttf",
            Self::Bahnschrift => "bahnschrift.ttf",
            Self::Consolas => "consola.ttf",
            Self::Georgia => "georgia.ttf",
        };
        [
            file,
            "calibri.ttf",
            "seguisym.ttf",
            "segoeui.ttf",
            "arial.ttf",
        ]
    }
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum KeyShape {
    /// Box with rounded corners.
    #[default]
    Rounded,
    /// Box with cut corners; Corner radius is the cut.
    Chamfer,
    /// No box: a bar under the label, Border width thick.
    Underline,
    /// Six sides, pointed left and right.
    Hexagon,
    /// Leaning parallelogram.
    Slant,
    /// Stepped pixel corners; Corner radius is the step.
    Pixel,
    /// Border only at the corners, like a targeting frame.
    Bracket,
    /// The outline in `points`: drawn by hand in the style editor or a CSS polygon.
    Custom,
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum LabelPosition {
    #[default]
    Center,
    /// Smaller label in the top-left corner, like on keycaps.
    Corner,
}

/// How keys look. A preset fills every option; a profile changes only some.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyStyle {
    /// Keys that differ from the rest, by name (`KeyW`): any of the key options, and `label`.
    #[schemars(skip)]
    pub keys: BTreeMap<String, toml::Table>,
    pub shape: KeyShape,
    /// Corners of the custom shape, in percent of the key.
    #[schemars(skip)]
    pub points: Vec<[f32; 2]>,
    /// Key face at rest. Uses Highlight opacity.
    pub key_color: Rgba,
    /// Bottom color of a gradient face; transparent = one color.
    #[schemars(title = "Key bottom")]
    pub key_color_2: Rgba,
    /// Border, or the bar of underline keys.
    pub outline_color: Rgba,
    pub label_color: Rgba,
    /// Key face while held.
    pub pressed_color: Rgba,
    /// Bottom color of a gradient while held; transparent = one color.
    #[schemars(title = "Pressed bottom")]
    pub pressed_color_2: Rgba,
    /// Border while held.
    #[schemars(title = "Pressed outline")]
    pub pressed_outline_color: Rgba,
    pub pressed_label_color: Rgba,
    /// Face color that fades out after a release.
    pub released_color: Rgba,
    /// Glow around held keys; its alpha is the strength.
    pub glow_color: Rgba,
    /// Glow blur radius, 0 = no glow.
    #[schemars(range(min = 0.0, max = 30.0))]
    pub glow_size: f32,
    /// Share of the glow that stays on at rest, 0 = only while held.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub idle_glow: f32,
    /// Height of the key side under the face; held keys sink by it. 0 = flat.
    #[schemars(range(min = 0.0, max = 12.0))]
    pub depth: f32,
    /// Side of 3D keys.
    pub edge_color: Rgba,
    /// Strength of the shine on the upper half of the face.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub gloss: f32,
    /// Width and height of a regular key; wide and tall keys scale with it.
    #[schemars(range(min = 20.0, max = 100.0))]
    pub key_size: f32,
    #[schemars(range(min = 0.0, max = 30.0))]
    pub key_gap: f32,
    /// 0 = no border.
    #[schemars(range(min = 0.0, max = 8.0))]
    pub border_width: f32,
    #[schemars(range(min = 0.0, max = 50.0))]
    pub corner_radius: f32,
    /// Missing glyphs come from Calibri and Segoe UI Symbol.
    pub font: FontChoice,
    /// Label size of a regular key.
    #[schemars(range(min = 6.0, max = 40.0))]
    pub font_size: f32,
    pub bold: bool,
    pub label_position: LabelPosition,
    /// Width of the skirt around the top of a sculpted keycap, 0 = flat.
    #[schemars(range(min = 0.0, max = 10.0))]
    pub bevel: f32,
    /// The case drawn behind the keys.
    pub plate_color: Rgba,
    /// Rim of the case.
    pub plate_edge_color: Rgba,
}

/// Options a single key can have of its own; the rest are shared by the whole keyboard.
pub const PER_KEY: [&str; 20] = [
    "shape",
    "key_color",
    "key_color_2",
    "outline_color",
    "label_color",
    "pressed_color",
    "pressed_color_2",
    "pressed_outline_color",
    "pressed_label_color",
    "released_color",
    "glow_color",
    "glow_size",
    "idle_glow",
    "edge_color",
    "bevel",
    "border_width",
    "corner_radius",
    "font_size",
    "bold",
    "label_position",
];

impl KeyStyle {
    /// This key's own style, if it has one, and its own label.
    pub fn for_key(&self, name: &str) -> Result<(Option<KeyStyle>, Option<String>)> {
        let Some(own) = self.keys.get(name) else {
            return Ok((None, None));
        };
        let mut own = own.clone();
        let label = match own.remove("label") {
            Some(v) => Some(v.try_into::<String>().context("label")?),
            None => None,
        };
        if own.is_empty() {
            return Ok((None, label));
        }
        let mut table = toml::Table::try_from(self).expect("style serializes");
        table.insert("keys".into(), toml::Table::new().into());
        for (option, value) in own {
            ensure!(
                PER_KEY.contains(&option.as_str()),
                "key {name}: {option:?} can't be set for one key"
            );
            table.insert(option, value);
        }
        let look: KeyStyle = table.try_into().with_context(|| format!("key {name}"))?;
        check_keys(&look).with_context(|| format!("key {name}"))?;
        Ok((Some(look), label))
    }
}

impl Default for KeyStyle {
    fn default() -> Self {
        KeyboardStyle::Classic.look()
    }
}

/// One mouse button's own options.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ButtonLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_color: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline_color: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed_color: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub released_color: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<f32>,
}

/// How the mouse looks: the preset's drawing, recolored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MouseLook {
    /// Buttons that differ from the rest, by `Mouse1`..`Mouse5`.
    #[schemars(skip)]
    pub buttons: BTreeMap<String, ButtonLook>,
    /// SVG of your own drawing, empty = the preset's.
    #[schemars(skip)]
    pub svg: String,
    /// Lines of the drawing.
    pub outline_color: Rgba,
    /// Filled parts of the drawing at rest.
    pub body_color: Rgba,
    /// Decorative details, e.g. light strips.
    pub accent_color: Rgba,
    /// Held buttons.
    pub pressed_color: Rgba,
    /// Fill that fades out after a release.
    pub released_color: Rgba,
    /// Wheel half and arrows on scroll.
    pub scroll_color: Rgba,
    /// Glow around held buttons, 0 = none.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub glow: f32,
}

impl Default for MouseLook {
    fn default() -> Self {
        MouseStyle::Base.look()
    }
}

/// How the gamepad lights up; the drawing itself comes with the preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GamepadLook {
    /// Held buttons and pulled triggers.
    pub pressed_color: Rgba,
    /// Fill that fades out after a release.
    pub released_color: Rgba,
    /// A, B, X and Y light up in the color of their letter, where the drawing has one.
    pub letter_colors: bool,
    /// Tint the stick cap while the stick is pushed (stronger = further).
    pub stick_highlight: bool,
    /// Tint of a pushed stick; differs from the pressed color so a push never looks like a click.
    pub stick_color: Rgba,
    /// Glow around held buttons, 0 = none.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub glow: f32,
}

/// A visual style a widget can pick with `style = "..."`.
pub trait Preset: Copy + Default + PartialEq + DeserializeOwned + Serialize + 'static {
    type Look: Serialize + DeserializeOwned;
    const ALL: &'static [Self];
    fn look(self) -> Self::Look;
    fn name(self) -> &'static str;
    fn about(self) -> &'static str;
    fn check(look: &Self::Look) -> Result<()>;
}

macro_rules! presets {
    ($name:ident, $look:ty, $check:path, $(#[$doc:meta])* { $($(#[$attr:meta])* $variant:ident = $label:literal: $about:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name {
            #[default]
            $(#[doc = $about] $(#[$attr])* $variant,)*
        }

        impl Preset for $name {
            type Look = $look;
            const ALL: &'static [Self] = &[$(Self::$variant),*];
            fn look(self) -> $look {
                self.build()
            }
            fn name(self) -> &'static str {
                match self { $(Self::$variant => $label,)* }
            }
            fn about(self) -> &'static str {
                match self { $(Self::$variant => $about,)* }
            }
            fn check(look: &$look) -> Result<()> {
                $check(look)
            }
        }
    };
}

presets!(KeyboardStyle, KeyStyle, check_keys, {
    Classic = "Classic Outline": "White outlines, green press with a blue glow.",
    Modern = "Modern": "Solid 3D keycaps that sink when pressed.",
    Minimal = "Minimal": "Just labels over thin bars that light up.",
    Neon = "Neon": "Glowing tubes that flare up and turn white when pressed.",
    Flat = "Flat": "Square paper tiles that invert when pressed.",
    Glass = "Glass": "See-through glossy keys with a cool glow.",
    Gaming = "Gaming": "Cut corners, corner labels and a red 3D press.",
    Typewriter = "Typewriter": "Round cream keys with brass rims.",
    Hive = "Hive": "Honeycomb keys that glow amber.",
    Slant = "Racing": "Leaning keys with an orange rush.",
    Pixel = "Pixel": "8-bit keys with stepped corners.",
    Hud = "HUD": "Corner brackets, like a targeting display.",
    Candy = "Candy": "Plump pastel pills that sink deep.",
    Retro = "Retro": "Tall beige keycaps from an old computer.",
    Terminal = "Terminal": "Green text on dark blocks.",
    Tangerine = "Tangerine": "White, charcoal and orange sculpted keycaps in a silver case.",
});

presets!(MouseStyle, MouseLook, check_mouse, {
    #[serde(alias = "classic", alias = "geometric")]
    Base = "Base": "Clean outline with brass presses.",
    Minimal = "Minimal Outline": "A thin capsule with a split and a small wheel.",
    Solid = "Solid": "Filled grey shell with clear gaps between buttons.",
    Cyber = "Cyber": "Angular shell with neon accent lines.",
    Gaming = "Modern Gaming": "Ergonomic shell with RGB strips and big side buttons.",
    Pixel = "Pixel": "An 8-bit mouse built from blocks.",
    Hud = "HUD": "Thin targeting wireframe with a crosshair.",
    Pebble = "Pebble": "A flat graphite travel mouse, smooth as a river stone.",
    // Its id in builds before the rename.
    #[serde(alias = "m3s")]
    Ultralight = "Ultralight": "Black ultralight gaming mouse with green wheel and side buttons.",
});

presets!(GamepadStyle, GamepadLook, check_gamepad, {
    Xbox = "Xbox Outline": "White lines of an Xbox controller, green presses.",
    Dualsense = "DualSense Outline": "White lines of a PS5 controller, green presses.",
    Carbon = "Carbon": "Matte black Xbox-style pad with colored letters.",
    Ceramic = "Ceramic": "White and black PS5-style pad with a blue light bar.",
    Strip = "Strip": "Only the controls, in one slim row that fits any corner.",
});

fn check_gamepad(s: &GamepadLook) -> Result<()> {
    in_range("glow", s.glow, 0.0, 1.0)
}

fn check_keys(s: &KeyStyle) -> Result<()> {
    for (name, value, min, max) in [
        ("glow_size", s.glow_size, 0.0, 30.0),
        ("idle_glow", s.idle_glow, 0.0, 1.0),
        ("depth", s.depth, 0.0, 12.0),
        ("gloss", s.gloss, 0.0, 1.0),
        ("key_size", s.key_size, 20.0, 100.0),
        ("key_gap", s.key_gap, 0.0, 30.0),
        ("border_width", s.border_width, 0.0, 8.0),
        ("corner_radius", s.corner_radius, 0.0, 50.0),
        ("font_size", s.font_size, 6.0, 40.0),
        ("bevel", s.bevel, 0.0, 10.0),
    ] {
        in_range(name, value, min, max)?;
    }
    ensure!(s.points.len() <= 64, "a shape takes at most 64 points");
    for p in &s.points {
        in_range("points", p[0], 0.0, 100.0)?;
        in_range("points", p[1], 0.0, 100.0)?;
    }
    ensure!(
        s.depth < s.key_size / 2.0,
        "depth must be under half of key_size"
    );
    Ok(())
}

fn check_mouse(s: &MouseLook) -> Result<()> {
    ensure!(s.svg.len() <= 256 * 1024, "the drawing is over 256 KB");
    for (name, button) in &s.buttons {
        ensure!(
            ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"].contains(&name.as_str()),
            "unknown mouse button {name:?} (Mouse1 to Mouse5)"
        );
        in_range("glow", button.glow.unwrap_or(0.0), 0.0, 1.0)?;
    }
    in_range("glow", s.glow, 0.0, 1.0)
}

fn in_range(name: &str, value: f32, min: f32, max: f32) -> Result<()> {
    ensure!(
        (min..=max).contains(&value),
        "{name} must be from {min} to {max}, got {value}"
    );
    Ok(())
}

/// Takes `style` and the preset's options out of a widget's `options`; what is left is the widget's own.
pub fn take<P: Preset>(options: &mut toml::Table) -> Result<(P, P::Look)> {
    let preset: P = match options.remove("style") {
        Some(v) => v.try_into().context("style")?,
        None => P::default(),
    };
    let mut table = toml::Table::try_from(preset.look()).expect("style serializes");
    for (key, value) in table.iter_mut() {
        let Some(v) = options.remove(key) else {
            continue;
        };
        // Single keys and buttons add to the preset's, option by option.
        match (key.as_str(), &mut *value, v) {
            ("keys" | "buttons", toml::Value::Table(preset), toml::Value::Table(own)) => {
                for (name, own) in own {
                    match (preset.get_mut(&name), own) {
                        (Some(toml::Value::Table(base)), toml::Value::Table(own)) => {
                            base.extend(own)
                        }
                        (_, own) => {
                            preset.insert(name, own);
                        }
                    }
                }
            }
            (_, value, v) => *value = v,
        }
    }
    let look: P::Look = table.try_into()?;
    P::check(&look)?;
    Ok((preset, look))
}

impl KeyboardStyle {
    fn build(self) -> KeyStyle {
        let classic = KeyStyle {
            shape: KeyShape::Rounded,
            points: Vec::new(),
            key_color: Rgba([0, 0, 0, 0]),
            key_color_2: Rgba([0, 0, 0, 0]),
            outline_color: Rgba::rgb(255, 255, 255),
            label_color: Rgba::rgb(255, 255, 255),
            pressed_color: Rgba::rgb(0x2D, 0xA0, 0x26),
            pressed_color_2: Rgba([0, 0, 0, 0]),
            pressed_outline_color: Rgba::rgb(255, 255, 255),
            pressed_label_color: Rgba::rgb(255, 255, 255),
            released_color: Rgba::rgb(0x96, 0xCF, 0x13),
            glow_color: Rgba::rgb(35, 173, 255),
            glow_size: 8.0,
            idle_glow: 0.0,
            depth: 0.0,
            edge_color: Rgba([0, 0, 0, 0]),
            gloss: 0.0,
            key_size: 44.0,
            key_gap: 4.0,
            border_width: 2.0,
            corner_radius: 10.0,
            font: FontChoice::Calibri,
            font_size: 20.0,
            bold: false,
            label_position: LabelPosition::Center,
            keys: BTreeMap::new(),
            bevel: 0.0,
            plate_color: Rgba([0, 0, 0, 0]),
            plate_edge_color: Rgba([0, 0, 0, 0]),
        };
        let none = Rgba([0, 0, 0, 0]);
        match self {
            Self::Classic => classic,
            Self::Modern => KeyStyle {
                key_color: Rgba::rgb(46, 49, 56),
                outline_color: Rgba::rgb(70, 74, 84),
                label_color: Rgba::rgb(228, 230, 235),
                pressed_color: Rgba::rgb(74, 128, 255),
                pressed_outline_color: Rgba::rgb(120, 162, 255),
                pressed_label_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([74, 128, 255, 140]),
                glow_color: none,
                glow_size: 0.0,
                depth: 4.0,
                edge_color: Rgba::rgb(22, 24, 28),
                key_size: 46.0,
                key_gap: 5.0,
                border_width: 1.0,
                corner_radius: 8.0,
                font: FontChoice::SegoeUi,
                font_size: 17.0,
                ..classic
            },
            Self::Minimal => KeyStyle {
                shape: KeyShape::Underline,
                outline_color: Rgba([255, 255, 255, 70]),
                label_color: Rgba([255, 255, 255, 170]),
                pressed_color: Rgba([255, 255, 255, 28]),
                pressed_outline_color: Rgba::rgb(255, 255, 255),
                pressed_label_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([255, 255, 255, 18]),
                glow_color: none,
                glow_size: 0.0,
                key_size: 36.0,
                key_gap: 4.0,
                border_width: 2.0,
                corner_radius: 4.0,
                font: FontChoice::SegoeUi,
                font_size: 16.0,
                ..classic
            },
            Self::Neon => KeyStyle {
                key_color: Rgba([12, 0, 28, 120]),
                outline_color: Rgba::rgb(255, 50, 200),
                label_color: Rgba::rgb(255, 170, 235),
                pressed_color: Rgba([255, 40, 180, 170]),
                pressed_outline_color: Rgba::rgb(255, 255, 255),
                pressed_label_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([150, 60, 255, 170]),
                glow_color: Rgba::rgb(255, 40, 200),
                glow_size: 10.0,
                idle_glow: 0.3,
                corner_radius: 12.0,
                font: FontChoice::Bahnschrift,
                font_size: 19.0,
                ..classic
            },
            Self::Flat => KeyStyle {
                key_color: Rgba([236, 239, 241, 235]),
                outline_color: none,
                label_color: Rgba::rgb(38, 50, 56),
                pressed_color: Rgba::rgb(38, 50, 56),
                pressed_outline_color: none,
                pressed_label_color: Rgba::rgb(236, 239, 241),
                released_color: Rgba([96, 125, 139, 200]),
                glow_color: none,
                glow_size: 0.0,
                key_size: 42.0,
                key_gap: 3.0,
                border_width: 0.0,
                corner_radius: 0.0,
                font: FontChoice::Arial,
                font_size: 17.0,
                bold: true,
                ..classic
            },
            Self::Glass => KeyStyle {
                key_color: Rgba([255, 255, 255, 34]),
                outline_color: Rgba([255, 255, 255, 150]),
                label_color: Rgba([255, 255, 255, 235]),
                pressed_color: Rgba([110, 200, 255, 140]),
                pressed_outline_color: Rgba::rgb(210, 240, 255),
                pressed_label_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([110, 200, 255, 80]),
                glow_color: Rgba([140, 215, 255, 170]),
                glow_size: 10.0,
                gloss: 0.16,
                border_width: 1.0,
                corner_radius: 12.0,
                font: FontChoice::SegoeUi,
                font_size: 18.0,
                ..classic
            },
            Self::Gaming => KeyStyle {
                shape: KeyShape::Chamfer,
                key_color: Rgba([16, 16, 20, 210]),
                outline_color: Rgba::rgb(255, 36, 64),
                label_color: Rgba::rgb(240, 240, 240),
                pressed_color: Rgba::rgb(255, 36, 64),
                pressed_outline_color: Rgba::rgb(255, 140, 150),
                pressed_label_color: Rgba::rgb(16, 16, 20),
                released_color: Rgba([255, 36, 64, 120]),
                glow_color: Rgba::rgb(255, 36, 64),
                glow_size: 8.0,
                depth: 3.0,
                edge_color: Rgba::rgb(110, 8, 24),
                key_size: 46.0,
                corner_radius: 9.0,
                font: FontChoice::Bahnschrift,
                font_size: 17.0,
                bold: true,
                label_position: LabelPosition::Corner,
                ..classic
            },
            Self::Typewriter => KeyStyle {
                key_color: Rgba::rgb(238, 230, 208),
                outline_color: Rgba::rgb(186, 146, 76),
                label_color: Rgba::rgb(48, 38, 30),
                pressed_color: Rgba::rgb(150, 44, 36),
                pressed_outline_color: Rgba::rgb(230, 196, 120),
                pressed_label_color: Rgba::rgb(250, 242, 224),
                released_color: Rgba([150, 44, 36, 120]),
                glow_color: none,
                glow_size: 0.0,
                depth: 5.0,
                edge_color: Rgba::rgb(74, 54, 30),
                key_size: 46.0,
                key_gap: 6.0,
                border_width: 3.0,
                corner_radius: 50.0,
                font: FontChoice::Georgia,
                font_size: 17.0,
                ..classic
            },
            Self::Hive => KeyStyle {
                shape: KeyShape::Hexagon,
                key_color: Rgba([34, 24, 6, 215]),
                outline_color: Rgba::rgb(255, 184, 28),
                label_color: Rgba::rgb(255, 214, 120),
                pressed_color: Rgba::rgb(255, 184, 28),
                pressed_outline_color: Rgba::rgb(255, 236, 170),
                pressed_label_color: Rgba::rgb(34, 24, 6),
                released_color: Rgba([255, 184, 28, 130]),
                glow_color: Rgba::rgb(255, 170, 0),
                glow_size: 9.0,
                key_size: 48.0,
                key_gap: 3.0,
                corner_radius: 5.0,
                font: FontChoice::Trebuchet,
                font_size: 16.0,
                bold: true,
                ..classic
            },
            Self::Slant => KeyStyle {
                shape: KeyShape::Slant,
                key_color: Rgba([24, 26, 32, 225]),
                outline_color: none,
                label_color: Rgba::rgb(255, 255, 255),
                pressed_color: Rgba::rgb(255, 106, 0),
                pressed_outline_color: none,
                pressed_label_color: Rgba::rgb(20, 10, 0),
                released_color: Rgba([255, 106, 0, 140]),
                glow_color: Rgba::rgb(255, 106, 0),
                glow_size: 10.0,
                depth: 3.0,
                edge_color: Rgba::rgb(255, 106, 0),
                border_width: 0.0,
                font: FontChoice::Bahnschrift,
                font_size: 19.0,
                bold: true,
                ..classic
            },
            Self::Pixel => KeyStyle {
                shape: KeyShape::Pixel,
                key_color: Rgba::rgb(40, 32, 68),
                outline_color: Rgba::rgb(130, 236, 120),
                label_color: Rgba::rgb(230, 255, 220),
                pressed_color: Rgba::rgb(130, 236, 120),
                pressed_outline_color: Rgba::rgb(255, 255, 255),
                pressed_label_color: Rgba::rgb(20, 16, 40),
                released_color: Rgba([130, 236, 120, 130]),
                glow_color: none,
                glow_size: 0.0,
                depth: 5.0,
                edge_color: Rgba::rgb(14, 10, 30),
                border_width: 3.0,
                corner_radius: 5.0,
                font: FontChoice::Consolas,
                font_size: 18.0,
                bold: true,
                ..classic
            },
            Self::Hud => KeyStyle {
                shape: KeyShape::Bracket,
                key_color: Rgba([0, 30, 40, 90]),
                outline_color: Rgba::rgb(80, 230, 255),
                label_color: Rgba::rgb(200, 248, 255),
                pressed_color: Rgba([80, 230, 255, 110]),
                pressed_outline_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([80, 230, 255, 60]),
                glow_color: Rgba::rgb(80, 230, 255),
                glow_size: 7.0,
                corner_radius: 3.0,
                font: FontChoice::Consolas,
                font_size: 17.0,
                ..classic
            },
            Self::Candy => KeyStyle {
                key_color: Rgba::rgb(255, 176, 206),
                outline_color: Rgba::rgb(255, 255, 255),
                label_color: Rgba::rgb(120, 36, 90),
                pressed_color: Rgba::rgb(150, 224, 214),
                pressed_outline_color: Rgba::rgb(255, 255, 255),
                pressed_label_color: Rgba::rgb(20, 90, 96),
                released_color: Rgba([150, 224, 214, 160]),
                glow_color: none,
                glow_size: 0.0,
                depth: 7.0,
                edge_color: Rgba::rgb(206, 92, 150),
                gloss: 0.45,
                key_size: 48.0,
                key_gap: 6.0,
                corner_radius: 20.0,
                font: FontChoice::Trebuchet,
                font_size: 18.0,
                bold: true,
                ..classic
            },
            Self::Retro => KeyStyle {
                key_color: Rgba::rgb(214, 205, 180),
                outline_color: Rgba::rgb(160, 150, 126),
                label_color: Rgba::rgb(60, 58, 52),
                pressed_color: Rgba::rgb(176, 168, 146),
                pressed_outline_color: Rgba::rgb(120, 112, 94),
                pressed_label_color: Rgba::rgb(20, 20, 18),
                released_color: Rgba([120, 112, 94, 110]),
                glow_color: none,
                glow_size: 0.0,
                depth: 9.0,
                edge_color: Rgba::rgb(128, 118, 96),
                key_size: 50.0,
                key_gap: 3.0,
                border_width: 1.0,
                corner_radius: 4.0,
                font: FontChoice::Verdana,
                font_size: 15.0,
                label_position: LabelPosition::Corner,
                ..classic
            },
            Self::Terminal => KeyStyle {
                key_color: Rgba([2, 14, 4, 225]),
                outline_color: none,
                label_color: Rgba::rgb(70, 255, 110),
                pressed_color: Rgba::rgb(70, 255, 110),
                pressed_outline_color: none,
                pressed_label_color: Rgba::rgb(0, 20, 4),
                released_color: Rgba([70, 255, 110, 90]),
                glow_color: Rgba::rgb(40, 220, 80),
                glow_size: 6.0,
                key_size: 40.0,
                key_gap: 2.0,
                border_width: 0.0,
                corner_radius: 0.0,
                font: FontChoice::Consolas,
                font_size: 16.0,
                label_position: LabelPosition::Corner,
                ..classic
            },
            Self::Tangerine => KeyStyle {
                key_color: Rgba::rgb(218, 220, 224),
                key_color_2: Rgba::rgb(236, 237, 240),
                outline_color: none,
                label_color: Rgba::rgb(92, 96, 112),
                pressed_color: Rgba::rgb(198, 98, 56),
                pressed_outline_color: none,
                pressed_label_color: Rgba::rgb(255, 255, 255),
                released_color: Rgba([198, 98, 56, 150]),
                glow_color: Rgba([214, 108, 62, 200]),
                glow_size: 7.0,
                edge_color: Rgba::rgb(168, 170, 178),
                key_size: 46.0,
                key_gap: 2.0,
                border_width: 0.0,
                corner_radius: 7.0,
                font: FontChoice::Arial,
                font_size: 17.0,
                label_position: LabelPosition::Corner,
                bevel: 4.0,
                plate_color: Rgba::rgb(212, 213, 216),
                plate_edge_color: Rgba::rgb(150, 152, 158),
                keys: tangerine_keys(),
                ..classic
            },
        }
    }
}

/// The dark grey and orange keycaps of the Tangerine board; the rest are the style's white ones.
fn tangerine_keys() -> BTreeMap<String, toml::Table> {
    let table = |text: &str| -> toml::Table { toml::from_str(text).expect("built-in keycap") };
    let dark = table(
        "key_color = [50, 52, 56]\nkey_color_2 = [66, 68, 73]\nlabel_color = [238, 239, 242]\nedge_color = [32, 33, 36]",
    );
    let orange = table(
        "key_color = [184, 86, 46]\nkey_color_2 = [204, 104, 62]\nlabel_color = [255, 236, 226]\nedge_color = [134, 58, 28]\n\
         pressed_color = [255, 255, 255]\npressed_label_color = [184, 86, 46]",
    );
    let knob = table(
        "label = \"\"\nkey_color = [240, 242, 245]\nkey_color_2 = [164, 168, 176]\nedge_color = [128, 130, 136]\ncorner_radius = 50.0\nbevel = 5.0",
    );
    let mut keys = BTreeMap::new();
    for name in [
        "F5",
        "F6",
        "F7",
        "F8",
        "Delete",
        "Backspace",
        "Tab",
        "CapsLock",
        "ShiftLeft",
        "ShiftRight",
        "ControlLeft",
        "SuperLeft",
        "AltLeft",
        "AltRight",
        "Fn",
        "ControlRight",
        "Insert",
        "End",
        "PageUp",
        "PageDown",
    ] {
        keys.insert(name.to_owned(), dark.clone());
    }
    for name in [
        "Escape",
        "Enter",
        "Space",
        "ArrowUp",
        "ArrowLeft",
        "ArrowDown",
        "ArrowRight",
    ] {
        keys.insert(name.to_owned(), orange.clone());
    }
    keys.insert("AudioVolumeMute".to_owned(), knob);
    keys
}

impl MouseStyle {
    fn build(self) -> MouseLook {
        let base = MouseLook {
            svg: String::new(),
            buttons: BTreeMap::new(),
            outline_color: Rgba::rgb(240, 240, 240),
            body_color: Rgba::rgb(240, 240, 240),
            accent_color: Rgba::rgb(240, 240, 240),
            pressed_color: Rgba::rgb(0xE2, 0xB0, 0x4A),
            released_color: Rgba([0xE2, 0xB0, 0x4A, 140]),
            scroll_color: Rgba::rgb(255, 214, 140),
            glow: 0.6,
        };
        match self {
            Self::Base => base,
            Self::Minimal => MouseLook {
                outline_color: Rgba([255, 255, 255, 200]),
                pressed_color: Rgba([255, 255, 255, 150]),
                released_color: Rgba([255, 255, 255, 70]),
                scroll_color: Rgba([255, 255, 255, 200]),
                glow: 0.0,
                ..base
            },
            Self::Solid => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(20, 21, 25),
                body_color: Rgba::rgb(64, 68, 77),
                accent_color: Rgba::rgb(110, 116, 128),
                pressed_color: Rgba::rgb(255, 176, 32),
                released_color: Rgba([255, 176, 32, 150]),
                scroll_color: Rgba::rgb(255, 210, 120),
                glow: 0.0,
            },
            Self::Cyber => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(0, 240, 210),
                body_color: Rgba([0, 40, 50, 150]),
                accent_color: Rgba::rgb(255, 0, 150),
                pressed_color: Rgba([0, 240, 210, 190]),
                released_color: Rgba([255, 0, 150, 150]),
                scroll_color: Rgba::rgb(255, 0, 150),
                glow: 0.8,
            },
            Self::Gaming => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(60, 64, 72),
                body_color: Rgba([22, 24, 28, 230]),
                accent_color: Rgba::rgb(130, 70, 255),
                pressed_color: Rgba::rgb(130, 70, 255),
                released_color: Rgba([0, 200, 255, 150]),
                scroll_color: Rgba::rgb(0, 200, 255),
                glow: 0.7,
            },
            Self::Pixel => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(130, 236, 120),
                body_color: Rgba::rgb(40, 32, 68),
                accent_color: Rgba::rgb(230, 255, 220),
                pressed_color: Rgba::rgb(130, 236, 120),
                released_color: Rgba([130, 236, 120, 130]),
                scroll_color: Rgba::rgb(255, 220, 90),
                glow: 0.0,
            },
            Self::Hud => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(80, 230, 255),
                body_color: Rgba([0, 30, 40, 90]),
                accent_color: Rgba([80, 230, 255, 170]),
                pressed_color: Rgba([80, 230, 255, 150]),
                released_color: Rgba([80, 230, 255, 70]),
                scroll_color: Rgba::rgb(255, 255, 255),
                glow: 0.6,
            },
            Self::Ultralight => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(92, 95, 102),
                body_color: Rgba::rgb(46, 47, 50),
                accent_color: Rgba::rgb(128, 214, 36),
                pressed_color: Rgba::rgb(206, 255, 130),
                released_color: Rgba([128, 214, 36, 150]),
                scroll_color: Rgba::rgb(255, 255, 255),
                glow: 0.4,
            },
            Self::Pebble => MouseLook {
                svg: String::new(),
                buttons: BTreeMap::new(),
                outline_color: Rgba::rgb(128, 132, 140),
                body_color: Rgba::rgb(56, 58, 63),
                accent_color: Rgba::rgb(20, 21, 24),
                pressed_color: Rgba::rgb(240, 150, 178),
                released_color: Rgba([240, 150, 178, 140]),
                scroll_color: Rgba::rgb(240, 150, 178),
                glow: 0.0,
            },
        }
    }

    pub fn svg(self) -> &'static str {
        match self {
            Self::Base => include_str!("../../assets/widgets/mouse-base.svg"),
            Self::Minimal => include_str!("../../assets/widgets/mouse-minimal.svg"),
            Self::Solid => include_str!("../../assets/widgets/mouse-solid.svg"),
            Self::Cyber => include_str!("../../assets/widgets/mouse-cyber.svg"),
            Self::Gaming => include_str!("../../assets/widgets/mouse-gaming.svg"),
            Self::Pixel => include_str!("../../assets/widgets/mouse-pixel.svg"),
            Self::Hud => include_str!("../../assets/widgets/mouse-hud.svg"),
            Self::Pebble => include_str!("../../assets/widgets/mouse-pebble.svg"),
            Self::Ultralight => include_str!("../../assets/widgets/mouse-ultralight.svg"),
        }
    }
}

impl GamepadStyle {
    fn build(self) -> GamepadLook {
        let outline = GamepadLook {
            pressed_color: Rgba::rgb(0x2D, 0xA0, 0x26),
            released_color: Rgba::rgb(0x96, 0xCF, 0x13),
            letter_colors: false,
            stick_highlight: true,
            stick_color: Rgba::rgb(35, 173, 255),
            glow: 1.0,
        };
        match self {
            Self::Xbox | Self::Dualsense => outline,
            Self::Carbon => GamepadLook {
                pressed_color: Rgba::rgb(236, 239, 243),
                released_color: Rgba([236, 239, 243, 120]),
                letter_colors: true,
                stick_color: Rgba([236, 239, 243, 150]),
                glow: 0.6,
                ..outline
            },
            Self::Ceramic => GamepadLook {
                pressed_color: Rgba::rgb(20, 92, 255),
                released_color: Rgba([20, 92, 255, 120]),
                stick_color: Rgba([40, 110, 255, 210]),
                glow: 0.55,
                ..outline
            },
            Self::Strip => GamepadLook {
                pressed_color: Rgba::rgb(242, 243, 245),
                released_color: Rgba([242, 243, 245, 110]),
                letter_colors: true,
                stick_color: Rgba([242, 243, 245, 170]),
                glow: 0.0,
                ..outline
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_read_with_and_without_alpha() {
        let t: toml::Table = toml::from_str("a = [1, 2, 3]\nb = [1, 2, 3, 4]").unwrap();
        let a: Rgba = t["a"].clone().try_into().unwrap();
        let b: Rgba = t["b"].clone().try_into().unwrap();
        assert_eq!((a, b), (Rgba([1, 2, 3, 255]), Rgba([1, 2, 3, 4])));
        assert_eq!(Vec::<u8>::from(a), vec![1, 2, 3], "opaque writes three");
        assert!(
            toml::Value::Array(vec![1.into(), 2.into()])
                .try_into::<Rgba>()
                .is_err()
        );
    }

    #[test]
    fn preset_then_overrides() {
        let mut options: toml::Table =
            toml::from_str("style = \"neon\"\npreset = \"full\"\noutline_color = [2, 2, 2]")
                .unwrap();
        let (preset, look) = take::<KeyboardStyle>(&mut options).unwrap();
        assert_eq!(preset, KeyboardStyle::Neon);
        assert_eq!(look.outline_color, Rgba::rgb(2, 2, 2), "override");
        assert_eq!(look.glow_size, 10.0, "preset value kept");
        assert_eq!(options.len(), 1, "only the widget's own options left");

        let mut old: toml::Table = toml::from_str("scroll_color = [1, 2, 3]").unwrap();
        let (preset, look) = take::<MouseStyle>(&mut old).unwrap();
        assert_eq!(preset, MouseStyle::Base, "no style = base");
        assert_eq!(
            look.scroll_color,
            Rgba::rgb(1, 2, 3),
            "old option still read"
        );
        for gone in ["classic", "geometric"] {
            let mut t: toml::Table = toml::from_str(&format!("style = \"{gone}\"")).unwrap();
            assert_eq!(
                take::<MouseStyle>(&mut t).unwrap().0,
                MouseStyle::Base,
                "{gone}"
            );
        }
    }

    #[test]
    fn bad_styles_are_rejected() {
        for text in [
            "key_size = 5",
            "style = \"comic\"",
            "font = \"comic\"",
            "pressed_color = [1, 2]",
            "depth = 30",
        ] {
            let mut table: toml::Table = toml::from_str(text).unwrap();
            assert!(take::<KeyboardStyle>(&mut table).is_err(), "{text}");
        }
    }

    #[test]
    fn every_preset_is_valid() {
        for p in KeyboardStyle::ALL {
            check_keys(&p.look()).unwrap();
        }
        for p in MouseStyle::ALL {
            check_mouse(&p.look()).unwrap();
        }
        for p in GamepadStyle::ALL {
            check_gamepad(&p.look()).unwrap();
        }
    }
}
