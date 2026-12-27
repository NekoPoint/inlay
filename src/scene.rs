//! A loaded profile: its widgets, their layout, and the overlay settings.

use std::time::Instant;

use anyhow::{Context, Result};

use crate::input::InputEvent;
use crate::profile::layout::{LayoutTree, arrange};
use crate::profile::{Anchor, Node, Profile};
use crate::widgets::adjusted::Adjusted;
use crate::widgets::{self, Canvas, Resources, Widget};

/// Where a widget sits, for the layout editor.
#[derive(Debug, Clone)]
pub struct Placement {
    /// x, y, width, height in logical px from the overlay's top-left.
    pub rect: [f32; 4],
    /// Movable pieces (keys), with rects from the widget's top-left.
    pub parts: Vec<(String, [f32; 4])>,
    /// Mouse buttons, the same way; nothing to move, only to pick.
    pub buttons: Vec<(String, [f32; 4])>,
    /// See [`Widget::inset`].
    pub inset: [f32; 2],
}

pub struct Scene {
    widgets: Vec<Box<dyn Widget>>,
    origins: Vec<(f32, f32)>,
    /// Logical px.
    pub size: (f32, f32),
    pub anchor: Anchor,
    pub offset: (f32, f32),
    pub opacity: f32,
    /// Separate highlight opacity; `None` when it equals `opacity` (one layer is enough).
    pub highlight_opacity: Option<f32>,
    pub scale: f32,
    pub monitor: usize,
}

impl Scene {
    /// The scene on the profile's own monitor.
    pub fn build(profile: &Profile, res: &Resources) -> Result<Self> {
        Self::build_for(profile, res, profile.monitor)
    }

    /// What `monitor` shows: the widgets that are on it, with their settings for it.
    pub fn build_for(profile: &Profile, res: &Resources, monitor: usize) -> Result<Self> {
        let mut widgets = Vec::new();
        let mut pinned = Vec::new();
        let mut own = Vec::new();
        let target = Target {
            monitor,
            main: profile.monitor,
        };
        let mut skipped = 0;
        let tree = build_tree(
            &profile.layout,
            res,
            target,
            &mut widgets,
            &mut pinned,
            &mut own,
            &mut skipped,
        )?;
        // A widget may live on another monitor only; a layout with none at all is a mistake.
        anyhow::ensure!(!widgets.is_empty() || skipped > 0, "layout has no widgets");
        let tree = tree.unwrap_or(LayoutTree::Row(Vec::new(), Default::default()));
        let there = (monitor != profile.monitor)
            .then(|| profile.monitors.get(&monitor.to_string()).cloned())
            .flatten()
            .unwrap_or_default();
        let anchor = there.anchor.unwrap_or(profile.anchor);
        let offset = there.offset.unwrap_or(profile.offset);
        let scale = there.scale.unwrap_or(profile.scale);
        let alpha = there.opacity.unwrap_or(profile.opacity);
        let high_alpha = there.highlight_opacity.or(profile.highlight_opacity);
        // Once any widget has its own opacity, each is drawn at its own and the whole isn't faded.
        let separate = own.iter().any(|(_, opacity)| opacity.is_some());
        let shared = (alpha, high_alpha.unwrap_or(alpha));
        let widgets: Vec<Box<dyn Widget>> = widgets
            .into_iter()
            .zip(own)
            .map(|(widget, (size, opacity))| {
                let opacity = separate.then(|| opacity.map_or(shared, |o| (o, o)));
                if size == 1.0 && opacity.is_none() {
                    widget
                } else {
                    Box::new(Adjusted::new(widget, size, opacity)) as Box<dyn Widget>
                }
            })
            .collect();

        let sizes: Vec<(f32, f32)> = widgets.iter().map(|w| w.size()).collect();
        let (mut origins, _) = arrange(&tree, &sizes, profile.gap);
        // Widgets placed in the layout editor keep their spot; the overlay box starts at the
        // top-left-most widget either way.
        for (origin, at) in origins.iter_mut().zip(&pinned) {
            if let Some(at) = at {
                *origin = (at[0], at[1]);
            }
        }
        for (origin, widget) in origins.iter_mut().zip(&widgets) {
            let (dx, dy) = widget.inset();
            *origin = (origin.0 - dx, origin.1 - dy);
        }
        let left = origins.iter().map(|o| o.0).reduce(f32::min).unwrap_or(0.0);
        let top = origins.iter().map(|o| o.1).reduce(f32::min).unwrap_or(0.0);
        let mut size = (0.0f32, 0.0f32);
        for (origin, (w, h)) in origins.iter_mut().zip(&sizes) {
            *origin = (origin.0 - left, origin.1 - top);
            size = (size.0.max(origin.0 + w), size.1.max(origin.1 + h));
        }
        let size = (size.0.max(1.0), size.1.max(1.0));
        Ok(Self {
            widgets,
            origins,
            size,
            anchor,
            offset: (offset[0], offset[1]),
            opacity: if separate { 1.0 } else { alpha },
            highlight_opacity: high_alpha.filter(|h| !separate && (h - alpha).abs() > f32::EPSILON),
            scale,
            monitor,
        })
    }

    /// Every widget's box and parts, in layout order (depth-first, as in the profile).
    pub fn placements(&self) -> Vec<Placement> {
        self.widgets
            .iter()
            .zip(&self.origins)
            .map(|(w, o)| {
                let (width, height) = w.size();
                Placement {
                    rect: [o.0, o.1, width, height],
                    parts: w.parts(),
                    buttons: w.buttons(),
                    inset: w.inset().into(),
                }
            })
            .collect()
    }

    /// True if any widget needs a redraw.
    pub fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        // No short-circuit: every widget must see every event.
        self.widgets
            .iter_mut()
            .fold(false, |dirty, w| w.on_input(event, now) | dirty)
    }

    /// Per-frame simulation step for every widget.
    pub fn tick(&mut self, now: Instant) {
        self.widgets.iter_mut().for_each(|w| w.tick(now));
    }

    pub fn uses_gamepads(&self) -> bool {
        self.widgets.iter().any(|w| w.uses_gamepads())
    }

    pub fn reset(&mut self) {
        self.widgets.iter_mut().for_each(|w| w.reset());
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.widgets.iter().any(|w| w.is_animating(now))
    }

    pub fn draw(&self, canvas: &mut Canvas, now: Instant) {
        for (widget, origin) in self.widgets.iter().zip(&self.origins) {
            widget.draw(canvas, *origin, now);
        }
    }
}

/// The monitor a scene is built for, and the profile's own one.
#[derive(Clone, Copy)]
struct Target {
    monitor: usize,
    main: usize,
}

/// A widget's options on `target`'s monitor, or `None` if it isn't on it.
fn on_screen(options: &toml::Table, target: Target) -> Result<Option<toml::Table>> {
    let mut options = options.clone();
    let listed: Vec<usize> = match options.remove("screens") {
        Some(v) => v.try_into().context("`screens` must be monitor numbers")?,
        None => vec![target.main],
    };
    let own = options.remove("screen");
    // Kept by the app window while it edits one screen.
    options.remove("_from");
    if !listed.contains(&target.monitor) {
        return Ok(None);
    }
    // Another monitor may have its own complete settings for this widget.
    if target.monitor != target.main
        && let Some(own) = own.as_ref().and_then(|o| o.get(target.monitor.to_string()))
    {
        options = own.clone().try_into().context("`screen` settings")?;
    }
    Ok(Some(options))
}

/// Widgets in depth-first order with their optional editor position `at = [x, y]`.
fn build_tree(
    node: &Node,
    res: &Resources,
    target: Target,
    widgets: &mut Vec<Box<dyn Widget>>,
    pinned: &mut Vec<Option<[f32; 2]>>,
    own: &mut Vec<(f32, Option<f32>)>,
    skipped: &mut usize,
) -> Result<Option<LayoutTree>> {
    Ok(Some(match node {
        Node::Widget { widget, options } => {
            let Some(mut options) = on_screen(options, target)? else {
                *skipped += 1;
                return Ok(None);
            };
            let at = match options.remove("at") {
                Some(at) => Some(at.try_into::<[f32; 2]>().context("`at` must be [x, y]")?),
                None => None,
            };
            let mut number = |key: &str, min: f32, max: f32| -> Result<Option<f32>> {
                let Some(value) = options.remove(key) else {
                    return Ok(None);
                };
                let value: f32 = value
                    .try_into()
                    .with_context(|| format!("`{key}` must be a number"))?;
                anyhow::ensure!(
                    (min..=max).contains(&value),
                    "`{key}` must be from {min} to {max}, got {value}"
                );
                Ok(Some(value))
            };
            let size = number("size", 0.2, 4.0)?.unwrap_or(1.0);
            let opacity = number("opacity", 0.0, 1.0)?;
            own.push((size, opacity));
            widgets.push(widgets::build(widget, &options, res)?);
            pinned.push(at);
            LayoutTree::Leaf(widgets.len() - 1)
        }
        Node::Row { row, align } => LayoutTree::Row(
            build_children(row, res, target, widgets, pinned, own, skipped)?,
            *align,
        ),
        Node::Column { column, align } => LayoutTree::Column(
            build_children(column, res, target, widgets, pinned, own, skipped)?,
            *align,
        ),
    }))
}

fn build_children(
    nodes: &[Node],
    res: &Resources,
    target: Target,
    widgets: &mut Vec<Box<dyn Widget>>,
    pinned: &mut Vec<Option<[f32; 2]>>,
    own: &mut Vec<(f32, Option<f32>)>,
    skipped: &mut usize,
) -> Result<Vec<LayoutTree>> {
    let mut out = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let built = build_tree(n, res, target, widgets, pinned, own, skipped)
            .with_context(|| format!("layout item {i}"))?;
        out.extend(built);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile;

    #[test]
    fn shipped_profiles_build() {
        let res = Resources::load().unwrap();
        let files = profile::list_profiles(std::path::Path::new("assets/profiles"));
        assert!(files.len() >= 2, "default, gamepad");
        for path in files {
            let p = Profile::load(&path).unwrap();
            let scene = Scene::build(&p, &res).unwrap_or_else(|e| panic!("{path:?}: {e:#}"));
            assert!(scene.size.0 > 0.0 && scene.size.1 > 0.0);
        }
        let starter = Profile::parse(profile::STARTER_PROFILE).unwrap();
        Scene::build(&starter, &res).expect("starter profile builds");
    }

    fn scene(layout: &str) -> Result<Scene> {
        let text = format!(
            "gap = 10
[layout]
{layout}"
        );
        Scene::build(&Profile::parse(&text).unwrap(), &Resources::load().unwrap())
    }

    #[test]
    fn pinned_widgets_keep_their_spot_from_the_top_left_one() {
        let auto = scene(r#"row = [{ widget = "mouse" }, { widget = "mouse" }]"#).unwrap();
        let [a, b] = [0, 1].map(|i| auto.placements()[i].rect);
        assert_eq!(b[0], a[2] + 10.0);

        let pinned = scene(
            r#"row = [{ widget = "mouse", at = [50, 70] }, { widget = "mouse", at = [300, 20] }]"#,
        )
        .unwrap();
        let [a, b] = [0, 1].map(|i| pinned.placements()[i].rect);
        assert_eq!((a[0], a[1]), (0.0, 50.0));
        assert_eq!((b[0], b[1]), (250.0, 0.0));
        assert_eq!(pinned.size, (250.0 + b[2], (50.0 + a[3]).max(b[3])));
    }

    #[test]
    fn bad_position_is_an_error() {
        assert!(scene(r#"row = [{ widget = "mouse", at = "left" }]"#).is_err());
    }

    #[test]
    fn key_offsets_move_one_key_and_grow_the_box() {
        let keyboard = |extra: &str| {
            let s = scene(&format!(r#"row = [{{ widget = "keyboard"{extra} }}]"#)).unwrap();
            let p = s.placements().remove(0);
            let w = p.parts.iter().find(|(n, _)| n == "KeyW").unwrap().1;
            let q = p.parts.iter().find(|(n, _)| n == "KeyQ").unwrap().1;
            (p.rect, w, q)
        };
        let (box0, w0, q0) = keyboard("");
        let (box1, w1, q1) = keyboard(", key_offsets = { KeyW = [0, 400] }");
        assert_eq!(q1, q0);
        assert_eq!((w1[0], w1[1]), (w0[0], w0[1] + 400.0));
        assert!(
            box1[3] > w1[1] + w1[3] && box1[2] == box0[2],
            "the box grows down to the moved key"
        );
        assert!(
            scene(r#"row = [{ widget = "keyboard", key_offsets = { Nope = [1, 1] } }]"#).is_err()
        );
    }

    /// Whether any pixel of the drawn profile is this opaque color.
    fn shows(layout: &str, rgb: [u8; 3]) -> bool {
        let s = scene(layout).unwrap();
        let (w, h) = s.size;
        let mut pixmap = tiny_skia::Pixmap::new(w.ceil() as u32, h.ceil() as u32).unwrap();
        let mut glow = crate::render::glow::GlowCache::default();
        let mut canvas = Canvas {
            pixmap: &mut pixmap,
            highlight: None,
            scale: 1.0,
            glow: &mut glow,
        };
        s.draw(&mut canvas, Instant::now());
        pixmap
            .pixels()
            .iter()
            .any(|p| p.alpha() == 255 && [p.red(), p.green(), p.blue()] == rgb)
    }

    #[test]
    fn one_key_and_one_button_take_their_own_colors() {
        let red = [255, 0, 0];
        let keyboard = |extra: &str| format!(r#"row = [{{ widget = "keyboard"{extra} }}]"#);
        assert!(!shows(&keyboard(""), red));
        assert!(shows(
            &keyboard(", keys = { KeyW = { key_color = [255, 0, 0] } }"),
            red
        ));
        let mouse =
            |extra: &str| format!(r#"row = [{{ widget = "mouse", style = "solid"{extra} }}]"#);
        assert!(!shows(&mouse(""), red));
        assert!(shows(
            &mouse(", buttons = { Mouse2 = { body_color = [255, 0, 0] } }"),
            red
        ));
    }

    #[test]
    fn mistyped_key_and_button_options_are_errors() {
        for widget in [
            r#"{ widget = "keyboard", keys = { KeyW = { colour = [1, 2, 3] } } }"#,
            r#"{ widget = "keyboard", keys = { KeyW = { key_size = 90 } } }"#,
            r#"{ widget = "mouse", buttons = { Mouse9 = { glow = 1 } } }"#,
        ] {
            assert!(scene(&format!("row = [{widget}]")).is_err(), "{widget}");
        }
    }

    #[test]
    fn the_compact_board_has_its_knob() {
        let s =
            scene(r#"row = [{ widget = "keyboard", preset = "compact", style = "tangerine" }]"#)
                .unwrap();
        let parts = &s.placements()[0].parts;
        assert_eq!(parts.len(), 83);
        assert!(parts.iter().any(|(n, _)| n == "AudioVolumeMute"));
    }

    #[test]
    fn the_mouse_says_where_its_buttons_are() {
        let s = scene(r#"row = [{ widget = "mouse", style = "ultralight" }]"#).unwrap();
        let placement = &s.placements()[0];
        let names: Vec<&str> = placement.buttons.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"]);
        assert!(
            placement.parts.is_empty(),
            "buttons can't be dragged like keys"
        );
        let [_, _, w, h] = placement.rect;
        for (name, [x, y, bw, bh]) in &placement.buttons {
            assert!(
                *x >= 0.0 && *y >= 0.0 && x + bw <= w && y + bh <= h,
                "{name}"
            );
        }
    }

    #[test]
    fn a_widget_can_be_resized_and_made_solid_on_its_own() {
        let row = |extra: &str| {
            format!(r#"row = [{{ widget = "keyboard"{extra} }}, {{ widget = "mouse" }}]"#)
        };
        let plain = scene(&row("")).unwrap().placements();
        let half = scene(&row(", size = 0.5")).unwrap().placements();
        assert_eq!(half[0].rect[2], plain[0].rect[2] / 2.0);
        assert_eq!(half[0].parts[0].1[2], plain[0].parts[0].1[2] / 2.0);
        assert_eq!(
            half[1].rect[2], plain[1].rect[2],
            "the mouse keeps its size"
        );

        // The profile's opacity no longer fades a widget that has its own.
        assert!(!shows(&row(", opacity = 0.5"), [255, 0, 0]));
        let red = ", keys = { KeyW = { key_color = [255, 0, 0] } }";
        assert!(shows(&row(&format!("{red}, opacity = 1.0")), [255, 0, 0]));
        assert!(!shows(&row(&format!("{red}, opacity = 0.5")), [255, 0, 0]));
        let solid = scene(&row(", opacity = 1.0")).unwrap();
        assert_eq!((solid.opacity, solid.highlight_opacity), (1.0, None));

        assert!(scene(&row(", size = 9")).is_err());
        assert!(scene(&row(", opacity = 2")).is_err());
    }

    #[test]
    fn a_widget_can_be_on_two_monitors_with_its_own_settings_there() {
        let profile = profile::Profile::parse(
            r#"
            [layout]
            row = [
                { widget = "keyboard", screens = [0, 1], screen = { "1" = { size = 0.5 } } },
                { widget = "mouse" },
            ]
            [monitors.1]
            anchor = "top-right"
            scale = 2.0
            "#,
        )
        .unwrap();
        let res = Resources::load().unwrap();
        let main = Scene::build(&profile, &res).unwrap();
        let other = Scene::build_for(&profile, &res, 1).unwrap();
        assert_eq!(main.placements().len(), 2);
        assert_eq!(
            other.placements().len(),
            1,
            "the mouse stays on the main screen"
        );
        assert_eq!(
            other.placements()[0].rect[2],
            main.placements()[0].rect[2] / 2.0
        );
        assert_eq!(
            (other.anchor, other.scale, other.monitor),
            (Anchor::TopRight, 2.0, 1)
        );
        assert_eq!((main.anchor, main.scale), (Anchor::BottomLeft, 1.0));
        assert_eq!(profile.other_monitors(), [1].into());

        // Only on the second monitor: the main one is empty, not broken.
        let away = scene(r#"row = [{ widget = "mouse", screens = [1] }]"#).unwrap();
        assert!(away.placements().is_empty());
        assert_eq!(away.size, (1.0, 1.0));
    }

    #[test]
    fn a_key_can_leave_the_keyboard_box_without_moving_the_others() {
        let at = |extra: &str| {
            let s = scene(&format!(
                r#"row = [{{ widget = "keyboard", at = [500, 500]{extra} }}, {{ widget = "mouse", at = [0, 0] }}]"#
            ))
            .unwrap();
            let [k, m] = <[Placement; 2]>::try_from(s.placements()).unwrap();
            let part = |name: &str| {
                let r = k.parts.iter().find(|(n, _)| n == name).unwrap().1;
                (k.rect[0] + r[0] - m.rect[0], k.rect[1] + r[1] - m.rect[1])
            };
            (part("KeyW"), part("KeyQ"))
        };
        let (w0, q0) = at("");
        let (w1, q1) = at(", key_offsets = { KeyW = [-200, -300] }");
        assert_eq!(q1, q0);
        assert_eq!(w1, (w0.0 - 200.0, w0.1 - 300.0));
    }
}

#[cfg(test)]
mod perf {
    use super::*;
    use crate::render::glow::GlowCache;
    use crate::render::{alpha_u8, over};
    use std::time::Duration;
    use tiny_skia::{Color, Pixmap};

    /// Draw time per widget type at 125% DPI, idle and with keys held: `cargo test widget_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn widget_cost() {
        let res = Resources::load().unwrap();
        let widgets = [
            ("keyboard", "preset = \"default\""),
            ("keyboard", "preset = \"full\""),
            ("mouse", ""),
            ("mouse-movement", ""),
            ("mouse-speed", ""),
            ("mouse-flick", ""),
            ("clicks-per-second", ""),
            ("gamepad", ""),
            ("gamepad", "style = \"dualsense\""),
            ("gamepad", "style = \"carbon\""),
            ("gamepad", "style = \"ceramic\""),
            ("gamepad", "style = \"strip\""),
        ];
        for (name, options) in widgets {
            let text = format!("[layout]\nwidget = \"{name}\"\n{options}\n");
            let mut scene = Scene::build(&Profile::parse(&text).unwrap(), &res).unwrap();
            let scale = 1.25;
            let (w, h) = scene.size;
            let mut pixmap =
                Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).unwrap();
            let mut glow = GlowCache::default();
            let start = Instant::now();
            let mut time = |scene: &mut Scene| {
                let frames = 60;
                let t = Instant::now();
                for i in 0..frames {
                    let now = start + Duration::from_millis(16 * i);
                    scene.tick(now);
                    pixmap.fill(Color::TRANSPARENT);
                    scene.draw(
                        &mut Canvas {
                            pixmap: &mut pixmap,
                            highlight: None,
                            scale,
                            glow: &mut glow,
                        },
                        now,
                    );
                }
                t.elapsed().as_secs_f64() * 1000.0 / frames as f64
            };
            let idle = time(&mut scene);
            crate::ui::feed_sample(&mut scene, start);
            let busy = time(&mut scene);
            println!("{name:<15} {options:<22} idle {idle:6.2} ms  busy {busy:6.2} ms");
        }
    }

    /// Per-frame cost like the app pays it: `cargo test --release frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn frame_cost() {
        let res = Resources::load().unwrap();
        let dpi = 1.25;
        for path in crate::profile::list_profiles(std::path::Path::new("assets/profiles")) {
            for split in [false, true] {
                let mut p = Profile::load(&path).unwrap();
                p.highlight_opacity = split.then_some(1.0).filter(|h| *h != p.opacity);
                let mut scene = Scene::build(&p, &res).unwrap();
                let scale = dpi * scene.scale;
                let (w, h) = scene.size;
                let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
                let mut base = Pixmap::new(pw, ph).unwrap();
                let mut layer = Pixmap::new(pw, ph).unwrap();
                let mut bgra = vec![0u8; (pw * ph * 4) as usize];
                let mut glow = GlowCache::default();
                let start = Instant::now();
                crate::ui::feed_sample(&mut scene, start);

                let frames = 120;
                let (mut draw, mut copy) = (Duration::ZERO, Duration::ZERO);
                for i in 0..frames {
                    let now = start + Duration::from_millis(16 * i);
                    // Keep the ring and speed busy, like a moving mouse.
                    scene.on_input(
                        &crate::input::InputEvent::MouseMove {
                            dx: 40.0,
                            dy: -12.0,
                        },
                        now,
                    );
                    let t = Instant::now();
                    scene.tick(now);
                    base.fill(Color::TRANSPARENT);
                    let split_layer = scene.highlight_opacity.map(|_| {
                        layer.fill(Color::TRANSPARENT);
                        &mut layer
                    });
                    scene.draw(
                        &mut Canvas {
                            pixmap: &mut base,
                            highlight: split_layer,
                            scale,
                            glow: &mut glow,
                        },
                        now,
                    );
                    draw += t.elapsed();
                    // Same work as LayeredSurface::present: BGRA copy, blending the highlight layer in.
                    let t = Instant::now();
                    let dst = bgra.as_chunks_mut::<4>().0.iter_mut();
                    let src = base.data().as_chunks::<4>().0;
                    match scene.highlight_opacity {
                        Some(hl) => {
                            let (bo, ho) = (alpha_u8(scene.opacity), alpha_u8(hl));
                            for ((d, s), h) in dst.zip(src).zip(layer.data().as_chunks::<4>().0) {
                                let [r, g, b, a] = over(*s, bo, *h, ho);
                                *d = [b, g, r, a];
                            }
                        }
                        None => {
                            for (d, s) in dst.zip(src) {
                                *d = [s[2], s[1], s[0], s[3]];
                            }
                        }
                    }
                    copy += t.elapsed();
                }
                let ms = |d: Duration| d.as_secs_f64() * 1000.0 / frames as f64;
                println!(
                    "{:<14} split={:<5} {pw}x{ph}  draw {:6.2} ms  copy {:5.2} ms",
                    crate::profile::display_name(&path),
                    split,
                    ms(draw),
                    ms(copy)
                );
            }
        }
    }
}

#[cfg(test)]
mod live_scene {
    use super::*;
    use crate::render::glow::GlowCache;
    use std::time::Duration;
    use tiny_skia::{Color, Pixmap};

    /// Full fps scene as the app draws it, after a wheel event; counts blue pixels.
    #[test]
    #[ignore = "writes target/snapshots/scene-fps-scroll.png"]
    fn fps_scene_scroll() {
        let res = Resources::load().unwrap();
        let p = Profile::load(std::path::Path::new("assets/profiles/default.toml")).unwrap();
        let mut scene = Scene::build(&p, &res).unwrap();
        let scale = 1.25 * scene.scale;
        let now = Instant::now();
        let ev = InputEvent::MouseWheel { x: 0.0, y: -1.0 };
        assert!(scene.on_input(&ev, now - Duration::from_millis(30)));
        let (w, h) = scene.size;
        let mut pixmap = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).unwrap();
        pixmap.fill(Color::BLACK);
        let mut glow = GlowCache::default();
        scene.tick(now);
        scene.draw(
            &mut Canvas {
                pixmap: &mut pixmap,
                highlight: None,
                scale,
                glow: &mut glow,
            },
            now,
        );
        let blue = pixmap
            .pixels()
            .iter()
            .filter(|p| p.blue() > 200 && p.red() < 100)
            .count();
        std::fs::create_dir_all("target/snapshots").unwrap();
        pixmap
            .save_png("target/snapshots/scene-fps-scroll.png")
            .unwrap();
        println!("blue pixels: {blue}");
        assert!(blue > 50, "scroll highlight missing in full scene");
    }
}
