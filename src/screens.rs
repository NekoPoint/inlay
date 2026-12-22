//! The overlay on other monitors: each gets its own window and shows its own profile, placed as that
//! profile says (corner, offset, size), on that monitor.

use std::time::Instant;

use anyhow::{Context, Result};
use tiny_skia::{Color, Pixmap};

use crate::input::InputEvent;
use crate::overlay::OverlayWindow;
use crate::render::glow::GlowCache;
use crate::scene::Scene;
use crate::widgets::Canvas;

pub struct Screen {
    pub window: OverlayWindow,
    pub scene: Scene,
    pixmap: Pixmap,
    highlight: Option<Pixmap>,
    glow: GlowCache,
}

impl Screen {
    /// A window for `scene` on the scene's monitor.
    pub fn new(scene: Scene) -> Result<Self> {
        let mut window = OverlayWindow::create()?;
        let (pixmap, highlight) = fit(&mut window, &scene)?;
        Ok(Self {
            window,
            scene,
            pixmap,
            highlight,
            glow: GlowCache::default(),
        })
    }

    /// Keeps the window, so a preview doesn't flash it.
    pub fn set_scene(&mut self, scene: Scene) -> Result<()> {
        (self.pixmap, self.highlight) = fit(&mut self.window, &scene)?;
        self.scene = scene;
        self.glow = GlowCache::default();
        Ok(())
    }

    /// True if the event changed what this screen shows.
    pub fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        self.scene.on_input(event, now)
    }

    /// Draws and presents; true while an animation needs more frames.
    pub fn render(&mut self, now: Instant) -> Result<bool> {
        if !self.window.is_visible() {
            return Ok(false);
        }
        self.scene.tick(now);
        self.pixmap.fill(Color::TRANSPARENT);
        if let Some(layer) = &mut self.highlight {
            layer.fill(Color::TRANSPARENT);
        }
        let dpi = self.window.scale();
        let scene = &self.scene;
        scene.draw(
            &mut Canvas {
                pixmap: &mut self.pixmap,
                highlight: self.highlight.as_mut(),
                scale: dpi * scene.scale,
                glow: &mut self.glow,
            },
            now,
        );
        let offset = (
            (scene.offset.0 * dpi).round() as i32,
            (scene.offset.1 * dpi).round() as i32,
        );
        let highlight = self.highlight.as_ref().zip(scene.highlight_opacity);
        self.window
            .present(&self.pixmap, highlight, scene.anchor, offset, scene.opacity)?;
        Ok(scene.is_animating(now))
    }
}

/// Moves `window` to the scene's monitor and makes canvases of the right size.
pub fn fit(window: &mut OverlayWindow, scene: &Scene) -> Result<(Pixmap, Option<Pixmap>)> {
    window.set_monitor(scene.monitor)?;
    let scale = window.scale() * scene.scale;
    let (w, h) = scene.size;
    let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
    let alloc = || Pixmap::new(pw, ph).context("pixmap alloc");
    let highlight = match scene.highlight_opacity {
        Some(_) => Some(alloc()?),
        None => None,
    };
    Ok((alloc()?, highlight))
}
