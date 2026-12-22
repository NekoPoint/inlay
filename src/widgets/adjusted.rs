//! A widget's own size and opacity (`size`, `opacity` next to its options), around any widget.

use std::cell::RefCell;
use std::time::Instant;

use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::{Canvas, Widget};
use crate::input::InputEvent;

pub struct Adjusted {
    inner: Box<dyn Widget>,
    size: f32,
    /// Outlines and labels, then pressed fills and glows; `None` when the profile's opacity applies.
    opacity: Option<(f32, f32)>,
    /// Scratch layers for drawing see-through: base and highlight.
    layers: RefCell<Option<(Pixmap, Pixmap)>>,
}

impl Adjusted {
    pub fn new(inner: Box<dyn Widget>, size: f32, opacity: Option<(f32, f32)>) -> Self {
        Self {
            inner,
            size,
            opacity,
            layers: RefCell::default(),
        }
    }

    fn scaled(&self, rects: Vec<(String, [f32; 4])>) -> Vec<(String, [f32; 4])> {
        rects
            .into_iter()
            .map(|(name, r)| (name, r.map(|v| v * self.size)))
            .collect()
    }
}

impl Widget for Adjusted {
    fn size(&self) -> (f32, f32) {
        let (w, h) = self.inner.size();
        (w * self.size, h * self.size)
    }

    fn inset(&self) -> (f32, f32) {
        let (x, y) = self.inner.inset();
        (x * self.size, y * self.size)
    }

    fn parts(&self) -> Vec<(String, [f32; 4])> {
        self.scaled(self.inner.parts())
    }

    fn buttons(&self) -> Vec<(String, [f32; 4])> {
        self.scaled(self.inner.buttons())
    }

    fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        self.inner.on_input(event, now)
    }

    fn tick(&mut self, now: Instant) {
        self.inner.tick(now);
    }

    fn uses_gamepads(&self) -> bool {
        self.inner.uses_gamepads()
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.inner.is_animating(now)
    }

    fn draw(&self, canvas: &mut Canvas, origin: (f32, f32), now: Instant) {
        let scale = canvas.scale * self.size;
        let Some((base_alpha, high_alpha)) = self.opacity else {
            let old = std::mem::replace(&mut canvas.scale, scale);
            let origin = (origin.0 / self.size, origin.1 / self.size);
            self.inner.draw(canvas, origin, now);
            canvas.scale = old;
            return;
        };
        // Whole pixels for the blit; the fraction stays with the widget's own drawing.
        let at = (origin.0 * canvas.scale, origin.1 * canvas.scale);
        let whole = (at.0.floor(), at.1.floor());
        let inside = ((at.0 - whole.0) / scale, (at.1 - whole.1) / scale);
        let (w, h) = self.inner.size();
        let (w, h) = ((w * scale).ceil() as u32 + 2, (h * scale).ceil() as u32 + 2);
        let mut layers = self.layers.borrow_mut();
        if layers
            .as_ref()
            .is_none_or(|(p, _)| (p.width(), p.height()) != (w, h))
        {
            *layers = Pixmap::new(w, h).zip(Pixmap::new(w, h));
        }
        let Some((base, high)) = layers.as_mut() else {
            return;
        };
        base.fill(tiny_skia::Color::TRANSPARENT);
        high.fill(tiny_skia::Color::TRANSPARENT);
        let split = base_alpha != high_alpha;
        let mut own = Canvas {
            pixmap: base,
            highlight: split.then_some(&mut *high),
            scale,
            glow: &mut *canvas.glow,
        };
        self.inner.draw(&mut own, inside, now);
        let mut put = |layer: &Pixmap, opacity: f32| {
            let paint = PixmapPaint {
                opacity,
                ..Default::default()
            };
            canvas.pixmap.draw_pixmap(
                whole.0 as i32,
                whole.1 as i32,
                layer.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        };
        if split {
            put(high, high_alpha);
        }
        put(base, base_alpha);
    }
}
