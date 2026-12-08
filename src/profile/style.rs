//! Visual styles of the keyboard and the mouse: a built-in preset picked by `style = "..."`
//! in the widget's table, with any of the preset's options overridden next to it.

use std::borrow::Cow;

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
    pub shape: KeyShape,
    /// Key face at rest. Uses Highlight opacity.
    pub key_color: Rgba,
    /// Border, or the bar of underline keys.
    pub outline_color: Rgba,
    pub label_color: Rgba,
    /// Key face while held.
    pub pressed_color: Rgba,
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
}

impl Default for KeyStyle {
    fn default() -> Self {
        KeyboardStyle::Classic.look()
    }
}

/// How the mouse looks: the preset's drawing, recolored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MouseLook {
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
        MouseStyle::Classic.look()
    }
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
    ($name:ident, $look:ty, $check:path, $(#[$doc:meta])* { $($variant:ident = $label:literal: $about:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name {
            #[default]
            $(#[doc = $about] $variant,)*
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
});

presets!(MouseStyle, MouseLook, check_mouse, {
    Classic = "Classic Outline": "The original outlined mouse with side buttons.",
    Minimal = "Minimal Outline": "A thin capsule with a split and a small wheel.",
    Solid = "Solid": "Filled grey shell with clear gaps between buttons.",
    Cyber = "Cyber": "Angular shell with neon accent lines.",
    Geometric = "Geometric": "Built from plain shapes: triangle buttons, round wheel.",
    Gaming = "Modern Gaming": "Ergonomic shell with RGB strips and big side buttons.",
});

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
    ] {
        in_range(name, value, min, max)?;
    }
    ensure!(
        s.depth < s.key_size / 2.0,
        "depth must be under half of key_size"
    );
    Ok(())
}

fn check_mouse(s: &MouseLook) -> Result<()> {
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
        if let Some(v) = options.remove(key) {
            *value = v;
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
            key_color: Rgba([0, 0, 0, 0]),
            outline_color: Rgba::rgb(255, 255, 255),
            label_color: Rgba::rgb(255, 255, 255),
            pressed_color: Rgba::rgb(0x2D, 0xA0, 0x26),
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
        }
    }
}

impl MouseStyle {
    fn build(self) -> MouseLook {
        let classic = MouseLook {
            outline_color: Rgba::rgb(255, 255, 255),
            body_color: Rgba::rgb(255, 255, 255),
            accent_color: Rgba::rgb(255, 255, 255),
            pressed_color: Rgba::rgb(0x2D, 0xA0, 0x26),
            released_color: Rgba::rgb(0x96, 0xCF, 0x13),
            scroll_color: Rgba::rgb(35, 173, 255),
            glow: 1.0,
        };
        match self {
            Self::Classic => classic,
            Self::Minimal => MouseLook {
                outline_color: Rgba([255, 255, 255, 200]),
                pressed_color: Rgba([255, 255, 255, 150]),
                released_color: Rgba([255, 255, 255, 70]),
                scroll_color: Rgba([255, 255, 255, 200]),
                glow: 0.0,
                ..classic
            },
            Self::Solid => MouseLook {
                outline_color: Rgba::rgb(20, 21, 25),
                body_color: Rgba::rgb(64, 68, 77),
                accent_color: Rgba::rgb(110, 116, 128),
                pressed_color: Rgba::rgb(255, 176, 32),
                released_color: Rgba([255, 176, 32, 150]),
                scroll_color: Rgba::rgb(255, 210, 120),
                glow: 0.0,
            },
            Self::Cyber => MouseLook {
                outline_color: Rgba::rgb(0, 240, 210),
                body_color: Rgba([0, 40, 50, 150]),
                accent_color: Rgba::rgb(255, 0, 150),
                pressed_color: Rgba([0, 240, 210, 190]),
                released_color: Rgba([255, 0, 150, 150]),
                scroll_color: Rgba::rgb(255, 0, 150),
                glow: 0.8,
            },
            Self::Geometric => MouseLook {
                outline_color: Rgba::rgb(250, 250, 250),
                body_color: Rgba([250, 250, 250, 40]),
                accent_color: Rgba::rgb(255, 214, 0),
                pressed_color: Rgba::rgb(255, 214, 0),
                released_color: Rgba([255, 214, 0, 140]),
                scroll_color: Rgba::rgb(255, 120, 60),
                glow: 0.0,
            },
            Self::Gaming => MouseLook {
                outline_color: Rgba::rgb(60, 64, 72),
                body_color: Rgba([22, 24, 28, 230]),
                accent_color: Rgba::rgb(130, 70, 255),
                pressed_color: Rgba::rgb(130, 70, 255),
                released_color: Rgba([0, 200, 255, 150]),
                scroll_color: Rgba::rgb(0, 200, 255),
                glow: 0.7,
            },
        }
    }

    pub fn svg(self) -> &'static str {
        match self {
            Self::Classic => include_str!("../../assets/widgets/mouse.svg"),
            Self::Minimal => include_str!("../../assets/widgets/mouse-minimal.svg"),
            Self::Solid => include_str!("../../assets/widgets/mouse-solid.svg"),
            Self::Cyber => include_str!("../../assets/widgets/mouse-cyber.svg"),
            Self::Geometric => include_str!("../../assets/widgets/mouse-geometric.svg"),
            Self::Gaming => include_str!("../../assets/widgets/mouse-gaming.svg"),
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
        assert_eq!(preset, MouseStyle::Classic, "no style = classic");
        assert_eq!(
            look.scroll_color,
            Rgba::rgb(1, 2, 3),
            "old option still read"
        );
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
    }
}
