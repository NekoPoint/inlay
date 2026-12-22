//! What the cursor effects look like: their settings and drawing. The overlay shows them around the
//! real cursor, the Cursor page draws the same pictures in its try-out field.

use std::collections::BTreeMap;
use std::path::Path as FsPath;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

/// `[r, g, b]`.
pub type Rgb = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClickShape {
    #[default]
    Ring,
    Circle,
    DoubleRing,
    Burst,
    Square,
    Cross,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HaloShape {
    #[default]
    Circle,
    Ring,
    Square,
    Glow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScrollShape {
    #[default]
    Chevron,
    Triangle,
    DoubleChevron,
}

/// A mark where a button is pressed. Percent values are of 100, sizes in logical px.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Clicks {
    pub on: bool,
    pub shape: ClickShape,
    pub size: u32,
    pub ms: u32,
    pub thickness: u32,
    pub opacity: u32,
    /// Starts big and closes in on the click.
    pub shrink: bool,
    pub left: Rgb,
    pub right: Rgb,
    pub middle: Rgb,
    pub side: Rgb,
}

impl Default for Clicks {
    fn default() -> Self {
        Self {
            on: false,
            shape: ClickShape::Ring,
            size: 70,
            ms: 450,
            thickness: 5,
            opacity: 100,
            shrink: false,
            left: [255, 176, 32],
            right: [64, 156, 255],
            middle: [80, 220, 120],
            side: [200, 110, 255],
        }
    }
}

/// A shape that follows the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Halo {
    pub on: bool,
    pub shape: HaloShape,
    pub size: u32,
    pub thickness: u32,
    pub opacity: u32,
    pub color: Rgb,
    /// Hide after this many seconds without moving; 0 = always shown.
    pub idle_s: u32,
}

impl Default for Halo {
    fn default() -> Self {
        Self {
            on: false,
            shape: HaloShape::Circle,
            size: 60,
            thickness: 2,
            opacity: 60,
            color: [255, 230, 80],
            idle_s: 0,
        }
    }
}

/// A mark that stays on the cursor while a button is held, in that button's click color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Held {
    pub on: bool,
    pub size: u32,
    pub opacity: u32,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            on: false,
            size: 40,
            opacity: 70,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Scroll {
    pub on: bool,
    pub shape: ScrollShape,
    pub size: u32,
    pub ms: u32,
    pub color: Rgb,
}

impl Default for Scroll {
    fn default() -> Self {
        Self {
            on: false,
            shape: ScrollShape::Chevron,
            size: 70,
            ms: 350,
            color: [80, 220, 120],
        }
    }
}

/// A fading line behind the moving cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Trail {
    pub on: bool,
    /// How long a point of the line lives.
    pub ms: u32,
    pub width: u32,
    pub opacity: u32,
    pub color: Rgb,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            on: false,
            ms: 300,
            width: 8,
            opacity: 70,
            color: [255, 90, 140],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CursorEffects {
    pub clicks: Clicks,
    pub halo: Halo,
    pub held: Held,
    pub scroll: Scroll,
    pub trail: Trail,
}

impl CursorEffects {
    /// Keeps hand-edited numbers drawable.
    pub fn clamped(mut self) -> Self {
        let c = &mut self.clicks;
        c.size = c.size.clamp(16, 300);
        c.ms = c.ms.clamp(80, 2000);
        c.thickness = c.thickness.clamp(1, 24);
        c.opacity = c.opacity.min(100);
        let h = &mut self.halo;
        h.size = h.size.clamp(10, 300);
        h.thickness = h.thickness.clamp(1, 24);
        h.opacity = h.opacity.min(100);
        h.idle_s = h.idle_s.min(60);
        self.held.size = self.held.size.clamp(8, 200);
        self.held.opacity = self.held.opacity.min(100);
        self.scroll.size = self.scroll.size.clamp(20, 300);
        self.scroll.ms = self.scroll.ms.clamp(80, 2000);
        let t = &mut self.trail;
        t.ms = t.ms.clamp(50, 1500);
        t.width = t.width.clamp(1, 40);
        t.opacity = t.opacity.min(100);
        self
    }

    /// Ready looks to start from.
    pub fn presets() -> [(&'static str, CursorEffects); 4] {
        let off = Self::default();
        let tutorial = Self {
            clicks: Clicks {
                on: true,
                size: 90,
                ms: 600,
                thickness: 6,
                ..off.clicks
            },
            halo: Halo {
                on: true,
                size: 70,
                opacity: 45,
                ..off.halo
            },
            held: Held {
                on: true,
                ..off.held
            },
            scroll: Scroll {
                on: true,
                ..off.scroll
            },
            ..off
        };
        let neon = Self {
            clicks: Clicks {
                on: true,
                shape: ClickShape::DoubleRing,
                size: 90,
                left: [0, 255, 220],
                right: [255, 40, 200],
                ..off.clicks
            },
            halo: Halo {
                on: true,
                shape: HaloShape::Glow,
                color: [0, 255, 220],
                size: 80,
                opacity: 80,
                ..off.halo
            },
            trail: Trail {
                on: true,
                color: [255, 40, 200],
                width: 10,
                ..off.trail
            },
            ..off
        };
        let minimal = Self {
            clicks: Clicks {
                on: true,
                size: 40,
                ms: 300,
                thickness: 3,
                opacity: 80,
                left: [255, 255, 255],
                right: [255, 255, 255],
                middle: [255, 255, 255],
                side: [255, 255, 255],
                ..off.clicks
            },
            ..off
        };
        [
            ("Tutorial", tutorial),
            ("Neon", neon),
            ("Minimal", minimal),
            ("All off", off),
        ]
    }
}

const SAVED_FILE: &str = "cursor-presets.toml";

/// The user's own presets by name.
pub type Saved = BTreeMap<String, CursorEffects>;

/// Empty without a file; a broken one is an error, so saving can't wipe it.
pub fn load_saved(dir: &FsPath) -> Result<Saved> {
    let text = match std::fs::read_to_string(dir.join(SAVED_FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Saved::new()),
        Err(e) => return Err(e).context(SAVED_FILE),
    };
    let saved: Saved = toml::from_str(&text).context(SAVED_FILE)?;
    Ok(saved.into_iter().map(|(n, fx)| (n, fx.clamped())).collect())
}

/// Saves `effects` as `name`, replacing it, or deletes it when `None`.
pub fn store(dir: &FsPath, name: &str, effects: Option<CursorEffects>) -> Result<Saved> {
    let mut saved = load_saved(dir)?;
    match effects {
        Some(fx) => saved.insert(name.to_owned(), fx),
        None => saved.remove(name),
    };
    let text = toml::to_string(&saved).context(SAVED_FILE)?;
    std::fs::write(dir.join(SAVED_FILE), text).context(SAVED_FILE)?;
    Ok(saved)
}

fn paint([r, g, b]: Rgb, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
    paint.anti_alias = true;
    paint
}

fn canvas(size: f32) -> Option<Pixmap> {
    let side = size.ceil() as u32 + 4;
    Pixmap::new(side, side)
}

fn stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

fn fill(pixmap: &mut Pixmap, path: &Path, paint: &Paint) {
    let ts = Transform::identity();
    pixmap.fill_path(path, paint, FillRule::Winding, ts, None);
}

fn line(pixmap: &mut Pixmap, path: &Path, paint: &Paint, width: f32) {
    pixmap.stroke_path(path, paint, &stroke(width), Transform::identity(), None);
}

fn circle(c: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(c, c, r.max(0.5))
}

fn square(c: f32, r: f32) -> Option<Path> {
    Rect::from_xywh(c - r, c - r, 2.0 * r.max(0.5), 2.0 * r.max(0.5)).map(PathBuilder::from_rect)
}

/// The click mark at `t`, 0..1 of its life; `scale` is physical px per logical.
pub fn click(fx: &Clicks, color: Rgb, t: f32, scale: f32) -> Option<Pixmap> {
    let size = fx.size as f32 * scale;
    let mut pixmap = canvas(size)?;
    let c = pixmap.width() as f32 / 2.0;
    let width = (fx.thickness as f32 * scale).min(size / 4.0);
    let eased = 1.0 - (1.0 - t) * (1.0 - t);
    let grown = if fx.shrink { 1.0 - eased } else { eased };
    let radius = (size / 2.0 - width) * (0.25 + 0.75 * grown);
    let alpha = fx.opacity as f32 / 100.0 * (1.0 - t);
    let solid = paint(color, alpha);
    let soft = paint(color, alpha * 0.3);
    match fx.shape {
        ClickShape::Ring => {
            let path = circle(c, radius)?;
            fill(&mut pixmap, &path, &soft);
            line(&mut pixmap, &path, &solid, width);
        }
        ClickShape::Circle => fill(
            &mut pixmap,
            &circle(c, radius)?,
            &paint(color, alpha * 0.75),
        ),
        ClickShape::DoubleRing => {
            line(&mut pixmap, &circle(c, radius)?, &solid, width);
            line(&mut pixmap, &circle(c, radius * 0.55)?, &solid, width * 0.7);
        }
        ClickShape::Square => {
            let path = square(c, radius * 0.85)?;
            fill(&mut pixmap, &path, &soft);
            line(&mut pixmap, &path, &solid, width);
        }
        ClickShape::Burst | ClickShape::Cross => {
            let rays = if fx.shape == ClickShape::Cross { 4 } else { 8 };
            let mut pb = PathBuilder::new();
            for i in 0..rays {
                let a = std::f32::consts::TAU * i as f32 / rays as f32;
                pb.move_to(c + a.cos() * radius * 0.5, c + a.sin() * radius * 0.5);
                pb.line_to(c + a.cos() * radius, c + a.sin() * radius);
            }
            line(&mut pixmap, &pb.finish()?, &solid, width);
        }
    }
    Some(pixmap)
}

/// What sits on the cursor itself: the halo, and the held mark in `held`'s color on top.
pub fn cursor_mark(
    fx: &CursorEffects,
    halo: bool,
    held: Option<Rgb>,
    scale: f32,
) -> Option<Pixmap> {
    let halo = (halo && fx.halo.on).then_some(&fx.halo);
    let held = held.filter(|_| fx.held.on);
    let halo_size = halo.map_or(0.0, |h| h.size as f32);
    let held_size = held.map_or(0.0, |_| fx.held.size as f32);
    let size = halo_size.max(held_size) * scale;
    if size <= 0.0 {
        return None;
    }
    let mut pixmap = canvas(size)?;
    let c = pixmap.width() as f32 / 2.0;
    if let Some(h) = halo {
        let width = h.thickness as f32 * scale;
        let r = h.size as f32 * scale / 2.0 - width;
        let alpha = h.opacity as f32 / 100.0;
        match h.shape {
            HaloShape::Circle => {
                let path = circle(c, r)?;
                fill(&mut pixmap, &path, &paint(h.color, alpha * 0.45));
                line(&mut pixmap, &path, &paint(h.color, alpha), width);
            }
            HaloShape::Ring => line(&mut pixmap, &circle(c, r)?, &paint(h.color, alpha), width),
            HaloShape::Square => {
                let path = square(c, r * 0.85)?;
                fill(&mut pixmap, &path, &paint(h.color, alpha * 0.3));
                line(&mut pixmap, &path, &paint(h.color, alpha), width);
            }
            // Thin discs on top of each other fade out toward the edge.
            HaloShape::Glow => {
                for i in (1..=10).rev() {
                    let path = circle(c, r * i as f32 / 10.0)?;
                    fill(&mut pixmap, &path, &paint(h.color, alpha * 0.11));
                }
            }
        }
    }
    if let Some(color) = held {
        let alpha = fx.held.opacity as f32 / 100.0;
        let width = 3.0 * scale;
        let path = circle(c, fx.held.size as f32 * scale / 2.0 - width)?;
        fill(&mut pixmap, &path, &paint(color, alpha * 0.6));
        line(&mut pixmap, &path, &paint(color, alpha), width);
    }
    Some(pixmap)
}

/// An arrow above or below the cursor, drifting the way the wheel turned.
pub fn scroll(fx: &Scroll, t: f32, up: bool, scale: f32) -> Option<Pixmap> {
    let size = fx.size as f32 * scale;
    let mut pixmap = canvas(size)?;
    let c = pixmap.width() as f32 / 2.0;
    let way = if up { -1.0 } else { 1.0 };
    let (w, h) = (size * 0.16, size * 0.11);
    let tip = c + way * (size * 0.3 + size * 0.14 * t);
    let color = paint(fx.color, 1.0 - t);
    let mut pb = PathBuilder::new();
    let tips: &[f32] = if fx.shape == ScrollShape::DoubleChevron {
        &[0.0, 1.1]
    } else {
        &[0.0]
    };
    for back in tips {
        let tip = tip - way * h * back;
        pb.move_to(c - w, tip - way * h);
        pb.line_to(c, tip);
        pb.line_to(c + w, tip - way * h);
    }
    if fx.shape == ScrollShape::Triangle {
        pb.close();
        let path = pb.finish()?;
        fill(&mut pixmap, &path, &color);
    } else {
        line(&mut pixmap, &pb.finish()?, &color, size * 0.08);
    }
    Some(pixmap)
}

/// The trail through `points` (physical px and age 0..1, oldest first), with where its top-left goes.
pub fn trail(fx: &Trail, points: &[(f32, f32, f32)], scale: f32) -> Option<(Pixmap, (i32, i32))> {
    if points.len() < 2 {
        return None;
    }
    let width = fx.width as f32 * scale;
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y, _) in points {
        (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
    }
    let (l, t) = ((l - width).floor(), (t - width).floor());
    // A cursor jumping across screens must not ask for a picture the size of the desktop.
    let w = ((r + width - l).ceil() as u32).min(4096);
    let h = ((b + width - t).ceil() as u32).min(4096);
    let mut pixmap = Pixmap::new(w.max(1), h.max(1))?;
    let alpha = fx.opacity as f32 / 100.0;
    for pair in points.windows(2) {
        let ((ax, ay, _), (bx, by, age)) = (pair[0], pair[1]);
        let left = (1.0 - age).clamp(0.0, 1.0);
        let mut pb = PathBuilder::new();
        pb.move_to(ax - l, ay - t);
        pb.line_to(bx - l, by - t);
        if let Some(path) = pb.finish() {
            let color = paint(fx.color, alpha * left);
            line(&mut pixmap, &path, &color, width * (0.3 + 0.7 * left));
        }
    }
    Some((pixmap, (l as i32, t as i32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(pixmap: &Pixmap, x: f32, y: f32) -> u8 {
        pixmap
            .pixel(
                (x * pixmap.width() as f32) as u32,
                (y * pixmap.height() as f32) as u32,
            )
            .map_or(0, |p| p.alpha())
    }

    fn painted(pixmap: &Pixmap) -> usize {
        pixmap.pixels().iter().filter(|p| p.alpha() > 0).count()
    }

    #[test]
    fn saved_presets_survive_and_a_broken_file_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("inlay_cursor_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let neon = CursorEffects::presets()[1].1;
        assert!(load_saved(&dir).unwrap().is_empty());
        store(&dir, "Мой стрим", Some(neon)).unwrap();
        assert_eq!(load_saved(&dir).unwrap()["Мой стрим"], neon);
        assert!(store(&dir, "Мой стрим", None).unwrap().is_empty());
        std::fs::write(dir.join(SAVED_FILE), "not toml [").unwrap();
        assert!(store(&dir, "a", Some(neon)).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join(SAVED_FILE)).unwrap(),
            "not toml ["
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_click_ring_grows_or_shrinks_and_fades() {
        let mut fx = Clicks {
            size: 100,
            ..Default::default()
        };
        let red = [255, 0, 0];
        let early = click(&fx, red, 0.0, 1.0).unwrap();
        let late = click(&fx, red, 0.9, 1.0).unwrap();
        assert!(painted(&late) > painted(&early), "has grown");
        assert!(
            alpha(&late, 0.5, 0.5) < alpha(&early, 0.5, 0.5),
            "has faded"
        );
        fx.shrink = true;
        let closing = click(&fx, red, 0.0, 1.0).unwrap();
        assert!(painted(&closing) > painted(&early), "starts big");
    }

    #[test]
    fn every_shape_and_preset_draws_something() {
        for shape in [
            ClickShape::Ring,
            ClickShape::Circle,
            ClickShape::DoubleRing,
            ClickShape::Burst,
            ClickShape::Square,
            ClickShape::Cross,
        ] {
            let fx = Clicks {
                shape,
                ..Default::default()
            };
            assert!(
                painted(&click(&fx, [1, 2, 3], 0.3, 1.0).unwrap()) > 0,
                "{shape:?}"
            );
        }
        for (name, fx) in CursorEffects::presets() {
            assert_eq!(fx.clamped(), fx, "{name} is within the limits");
            let mark = cursor_mark(&fx, true, Some([9, 9, 9]), 1.0);
            assert_eq!(mark.is_some(), fx.halo.on || fx.held.on, "{name}");
        }
        for shape in [
            ScrollShape::Chevron,
            ScrollShape::Triangle,
            ScrollShape::DoubleChevron,
        ] {
            let fx = Scroll {
                shape,
                ..Default::default()
            };
            let up = scroll(&fx, 0.0, true, 1.0).unwrap();
            assert!(painted(&up) > 0, "{shape:?}");
            assert_eq!(alpha(&up, 0.5, 0.85), 0, "{shape:?} stays above");
        }
    }

    #[test]
    fn a_trail_covers_its_points_and_no_more() {
        let fx = Trail::default();
        let (pixmap, at) = trail(&fx, &[(100.0, 100.0, 0.5), (160.0, 100.0, 0.0)], 1.0).unwrap();
        assert_eq!(at, (92, 92));
        assert_eq!((pixmap.width(), pixmap.height()), (76, 16));
        assert!(painted(&pixmap) > 0);
        assert!(trail(&fx, &[(1.0, 1.0, 0.0)], 1.0).is_none());
    }
}
