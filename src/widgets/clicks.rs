//! Clicks and key presses in the last second, each with the best second so far.

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::Deserialize;
use tiny_skia::{Color, FillRule, Paint, Transform};

use super::{Canvas, Widget};
use crate::input::InputEvent;
use crate::render::text::Font;

const MARGIN: f32 = 10.0;
const SECOND: Duration = Duration::from_secs(1);

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct ClicksOptions {
    /// Mouse clicks per second (left and right button).
    pub clicks: bool,
    /// Key presses per second.
    pub keys: bool,
    /// Show the best second since the profile was loaded.
    pub peak: bool,
    #[schemars(range(min = 10.0, max = 200.0))]
    pub font_size: f32,
    #[schemars(extend("format" = "color"))]
    pub color: [u8; 3],
    #[schemars(extend("format" = "color"))]
    pub label_color: [u8; 3],
}

impl Default for ClicksOptions {
    fn default() -> Self {
        Self {
            clicks: true,
            keys: true,
            peak: true,
            font_size: 44.0,
            color: [255, 255, 255],
            label_color: [190, 190, 190],
        }
    }
}

#[derive(Default)]
struct Counter {
    label: &'static str,
    recent: VecDeque<Instant>,
    peak: usize,
}

impl Counter {
    fn press(&mut self, now: Instant) {
        self.drop_old(now);
        self.recent.push_back(now);
        self.peak = self.peak.max(self.recent.len());
    }

    fn drop_old(&mut self, now: Instant) {
        while self
            .recent
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= SECOND)
        {
            self.recent.pop_front();
        }
    }
}

pub struct ClicksWidget {
    font: Rc<Font>,
    options: ClicksOptions,
    clicks: Counter,
    keys: Counter,
    column: f32,
    size: (f32, f32),
}

impl ClicksWidget {
    pub fn new(font: &Rc<Font>, options: ClicksOptions) -> Result<Self> {
        anyhow::ensure!(options.clicks || options.keys, "clicks or keys must be on");
        anyhow::ensure!(
            (10.0..=200.0).contains(&options.font_size),
            "font_size must be 10..=200"
        );
        let px = options.font_size;
        let small = px * 0.35;
        // Wide enough for three digits and the labels, so nothing jumps.
        let column = font
            .width("888", px)
            .max(font.width("CLICKS/S", small))
            .max(font.width("max 888", small));
        let columns = f32::from(u8::from(options.clicks) + u8::from(options.keys));
        let lines = if options.peak { 2.0 } else { 1.0 };
        let size = (
            columns * column + (columns - 1.0) * MARGIN + 2.0 * MARGIN,
            px + lines * small * 1.4 + 2.0 * MARGIN,
        );
        Ok(Self {
            font: Rc::clone(font),
            clicks: Counter {
                label: "CLICKS/S",
                ..Default::default()
            },
            keys: Counter {
                label: "KEYS/S",
                ..Default::default()
            },
            options,
            column,
            size,
        })
    }
}

impl Widget for ClicksWidget {
    fn size(&self) -> (f32, f32) {
        self.size
    }

    fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        use crate::input::MouseButton::{Left, Right};
        match *event {
            InputEvent::MouseButton {
                button: Left | Right,
                pressed: true,
            } if self.options.clicks => self.clicks.press(now),
            InputEvent::Key { pressed: true, .. } if self.options.keys => self.keys.press(now),
            _ => return false,
        }
        true
    }

    fn tick(&mut self, now: Instant) {
        self.clicks.drop_old(now);
        self.keys.drop_old(now);
    }

    /// The peaks stay: hiding the overlay doesn't end the session.
    fn reset(&mut self) {
        self.clicks.recent.clear();
        self.keys.recent.clear();
    }

    fn is_animating(&self, _now: Instant) -> bool {
        !self.clicks.recent.is_empty() || !self.keys.recent.is_empty()
    }

    fn draw(&self, canvas: &mut Canvas, origin: (f32, f32), _now: Instant) {
        let s = canvas.scale;
        let ts = Transform::from_row(s, 0.0, 0.0, s, origin.0 * s, origin.1 * s);
        let px = self.options.font_size;
        let small = px * 0.35;
        let mut text = |text: &str, px: f32, center: f32, baseline: f32, [r, g, b]: [u8; 3]| {
            let left = center - self.font.width(text, px) / 2.0;
            if let Some(path) = self.font.line_path(text, px, left, baseline) {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgba8(r, g, b, 255));
                canvas
                    .pixmap
                    .fill_path(&path, &paint, FillRule::Winding, ts, None);
            }
        };
        let shown = [
            self.options.clicks.then_some(&self.clicks),
            self.options.keys.then_some(&self.keys),
        ];
        for (i, counter) in shown.into_iter().flatten().enumerate() {
            let center = MARGIN + self.column / 2.0 + i as f32 * (self.column + MARGIN);
            let number = MARGIN + px * 0.8;
            let label = number + small * 1.4;
            let value = counter.recent.len().to_string();
            text(&value, px, center, number, self.options.color);
            text(
                counter.label,
                small,
                center,
                label,
                self.options.label_color,
            );
            if self.options.peak {
                let best = format!("max {}", counter.peak);
                let below = label + small * 1.4;
                text(&best, small, center, below, self.options.label_color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{KeyCode, MouseButton};
    use crate::widgets::snapshot::render_snapshot;

    fn widget() -> ClicksWidget {
        let font = Rc::new(Font::load_system(&["verdana.ttf", "arial.ttf"]).unwrap());
        ClicksWidget::new(&font, ClicksOptions::default()).unwrap()
    }

    #[test]
    fn counts_the_last_second_and_keeps_the_best_one() {
        let mut w = widget();
        let t = Instant::now();
        let click = InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        };
        for i in 0..5 {
            w.on_input(&click, t + Duration::from_millis(i * 100));
        }
        w.on_input(
            &InputEvent::Key {
                key: KeyCode::KeyW,
                pressed: true,
            },
            t,
        );
        assert_eq!((w.clicks.recent.len(), w.keys.recent.len()), (5, 1));
        w.tick(t + Duration::from_millis(1150));
        assert_eq!((w.clicks.recent.len(), w.clicks.peak), (3, 5));
        w.tick(t + Duration::from_secs(3));
        assert!(!w.is_animating(t), "idle again");
        w.reset();
        assert_eq!(w.clicks.peak, 5);
    }

    #[test]
    #[ignore = "writes target/snapshots/clicks.png"]
    fn snapshot() {
        let mut w = widget();
        let now = Instant::now();
        for _ in 0..12 {
            w.clicks.press(now);
        }
        w.keys.press(now);
        render_snapshot(&mut w, "clicks", now);
    }
}
