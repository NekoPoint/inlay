//! What the mouse cursor does on screen for viewers: a ring where a button is clicked, a halo that
//! follows it (filled while a button is held) and arrows for the wheel. Each is a small click-through
//! window of its own for the screen; the OBS cursor source gets their positions and draws them itself.

use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::{Value, json};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::cursor_style::{self as style, CursorEffects, Rgb};
use crate::input::{InputEvent, MouseButton};
use crate::overlay::OverlayWindow;

/// Clicks and wheel notches on screen at once; older ones give way.
const MARKS: usize = 8;
const TRAIL_POINTS: usize = 128;

#[derive(Clone, Copy)]
enum Kind {
    Click(Rgb),
    Scroll { up: bool },
}

struct Mark {
    /// Made when first shown on screen.
    window: Option<OverlayWindow>,
    at: POINT,
    scale: f32,
    started: Instant,
    kind: Kind,
}

#[derive(Default)]
pub struct CursorFx {
    settings: CursorEffects,
    /// The halo and the held mark share the window on the cursor.
    on_cursor: Option<OverlayWindow>,
    trail_window: Option<OverlayWindow>,
    trail: Vec<(POINT, Instant)>,
    marks: Vec<Mark>,
    /// Finished marks' windows, for the next ones.
    spare: Vec<OverlayWindow>,
    held: Option<MouseButton>,
    moved: Option<Instant>,
    /// Where effects go now: screen windows, the OBS cursor source, both or neither.
    screen: bool,
    stream: bool,
    hide_from_capture: bool,
}

impl CursorFx {
    pub fn set(&mut self, settings: CursorEffects) {
        let settings = settings.clamped();
        // Every preview edit of a profile lands here; only a real change restarts the effects.
        if settings != self.settings {
            self.settings = settings;
            self.forget();
        }
    }

    /// The screen windows, with the overlay on screen.
    pub fn set_visible(&mut self, screen: bool) {
        if self.screen && !screen {
            self.on_cursor = None;
            self.trail_window = None;
            self.marks.iter_mut().for_each(|m| m.window = None);
            self.spare.clear();
        }
        self.screen = screen;
        self.drop_if_unseen();
    }

    /// The OBS cursor source, while a page reads it.
    pub fn set_stream(&mut self, stream: bool) {
        self.stream = stream;
        self.drop_if_unseen();
    }

    fn drop_if_unseen(&mut self) {
        if !self.screen && !self.stream {
            self.forget();
            self.held = None;
        }
    }

    pub fn set_hidden_from_capture(&mut self, hidden: bool) {
        self.hide_from_capture = hidden;
        // Made again, with the new setting, when next needed.
        self.forget();
        self.spare.clear();
    }

    fn forget(&mut self) {
        self.on_cursor = None;
        self.trail_window = None;
        self.trail.clear();
        self.marks.clear();
        self.moved = None;
    }

    /// True if the next frame has something to draw or move.
    pub fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        if !self.screen && !self.stream {
            return false;
        }
        match *event {
            InputEvent::MouseButton { button, pressed } => {
                if pressed {
                    self.held = Some(button);
                    if self.settings.clicks.on {
                        self.mark(Kind::Click(self.color(button)), now);
                    }
                } else if self.held == Some(button) {
                    self.held = None;
                }
                self.settings.clicks.on || self.follows()
            }
            InputEvent::MouseWheel { y, .. } if y != 0.0 && self.settings.scroll.on => {
                self.mark(Kind::Scroll { up: y > 0.0 }, now);
                true
            }
            InputEvent::MouseMove { .. } => {
                self.moved = Some(now);
                if self.settings.trail.on
                    && let Some((at, _)) = cursor()
                    && self.trail.last().is_none_or(|(p, _)| *p != at)
                {
                    if self.trail.len() >= TRAIL_POINTS {
                        self.trail.remove(0);
                    }
                    self.trail.push((at, now));
                }
                self.follows() || self.settings.trail.on
            }
            _ => false,
        }
    }

    fn follows(&self) -> bool {
        self.settings.halo.on || self.settings.held.on
    }

    fn color(&self, button: MouseButton) -> Rgb {
        let clicks = &self.settings.clicks;
        match button {
            MouseButton::Left => clicks.left,
            MouseButton::Right => clicks.right,
            MouseButton::Middle => clicks.middle,
            _ => clicks.side,
        }
    }

    fn window(&mut self) -> Result<OverlayWindow> {
        let window = match self.spare.pop() {
            Some(window) => window,
            None => OverlayWindow::create()?,
        };
        if self.hide_from_capture {
            window.set_hidden_from_capture(true);
        }
        Ok(window)
    }

    fn mark(&mut self, kind: Kind, now: Instant) {
        let Some((at, scale)) = cursor() else {
            return;
        };
        if self.marks.len() >= MARKS {
            let old = self.marks.remove(0);
            self.spare.extend(old.window);
        }
        self.marks.push(Mark {
            window: None,
            at,
            scale,
            started: now,
            kind,
        });
    }

    /// Draws every effect on screen; true while something is still fading.
    pub fn render(&mut self, now: Instant) -> Result<bool> {
        if !self.screen && !self.stream {
            return Ok(false);
        }
        self.render_marks(now)?;
        let trailing = self.render_trail(now)?;
        let waiting = self.render_on_cursor(now)?;
        Ok(trailing || waiting || !self.marks.is_empty())
    }

    fn render_marks(&mut self, now: Instant) -> Result<()> {
        let settings = self.settings;
        let mut i = 0;
        while i < self.marks.len() {
            let mark = &mut self.marks[i];
            let ms = match mark.kind {
                Kind::Click(_) => settings.clicks.ms,
                Kind::Scroll { .. } => settings.scroll.ms,
            };
            let lasts = Duration::from_millis(ms.into());
            let t = now.saturating_duration_since(mark.started).as_secs_f32() / lasts.as_secs_f32();
            if t >= 1.0 {
                if let Some(mut window) = self.marks.remove(i).window {
                    window.set_visible(false);
                    self.spare.push(window);
                }
                continue;
            }
            let pixmap = match mark.kind {
                Kind::Click(color) => style::click(&settings.clicks, color, t, mark.scale),
                Kind::Scroll { up } => style::scroll(&settings.scroll, t, up, mark.scale),
            };
            if let Some(pixmap) = pixmap {
                let at = mark.at;
                if self.screen {
                    if self.marks[i].window.is_none() {
                        self.marks[i].window = Some(self.window()?);
                    }
                    if let Some(window) = &mut self.marks[i].window {
                        window.set_visible(true);
                        window.present_centered(&pixmap, at)?;
                        // Context menus, tooltips and the taskbar are topmost too and may have
                        // come later.
                        window.raise();
                    }
                }
            }
            i += 1;
        }
        Ok(())
    }

    fn render_trail(&mut self, now: Instant) -> Result<bool> {
        let fx = self.settings.trail;
        let lasts = Duration::from_millis(fx.ms.into());
        self.trail
            .retain(|(_, born)| now.saturating_duration_since(*born) < lasts);
        let points: Vec<(f32, f32, f32)> = self
            .trail
            .iter()
            .map(|(p, born)| {
                let age = now.saturating_duration_since(*born).as_secs_f32() / lasts.as_secs_f32();
                (p.x as f32, p.y as f32, age)
            })
            .collect();
        let scale = cursor().map_or(1.0, |(_, scale)| scale);
        let drawn = style::trail(&fx, &points, scale);
        if self.screen && drawn.is_some() && self.trail_window.is_none() {
            self.trail_window = Some(self.window()?);
        }
        if let Some(window) = &mut self.trail_window {
            match drawn {
                Some((pixmap, (x, y))) => {
                    window.set_visible(true);
                    window.present_at(&pixmap, POINT { x, y })?;
                    window.raise();
                }
                None => window.set_visible(false),
            }
        }
        Ok(!self.trail.is_empty())
    }

    /// True while the halo is due to hide, so frames keep coming until it does.
    fn render_on_cursor(&mut self, now: Instant) -> Result<bool> {
        let idle = self.settings.halo.idle_s > 0;
        let halo = self.halo_shown(now);
        let held = self.held.map(|b| self.color(b));
        let drawn = cursor().and_then(|(at, scale)| {
            style::cursor_mark(&self.settings, halo, held, scale).map(|pixmap| (pixmap, at))
        });
        if self.screen && drawn.is_some() && self.on_cursor.is_none() {
            self.on_cursor = Some(self.window()?);
        }
        if let Some(window) = &mut self.on_cursor {
            match drawn {
                Some((pixmap, at)) => {
                    window.set_visible(true);
                    window.present_centered(&pixmap, at)?;
                    window.raise();
                }
                None => window.set_visible(false),
            }
        }
        Ok(halo && idle)
    }

    fn halo_shown(&self, now: Instant) -> bool {
        let idle = Duration::from_secs(self.settings.halo.idle_s.into());
        let still = !idle.is_zero()
            && self
                .moved
                .is_none_or(|t| now.saturating_duration_since(t) >= idle);
        self.settings.halo.on && !still
    }

    /// What the OBS cursor page draws, with positions in desktop px.
    pub fn snapshot(&self, now: Instant) -> Value {
        let age = |born: Instant, ms: u32| {
            now.saturating_duration_since(born).as_secs_f32() * 1000.0 / ms as f32
        };
        let fx = &self.settings;
        let marks: Vec<Value> = self
            .marks
            .iter()
            .map(|m| {
                let POINT { x, y } = m.at;
                match m.kind {
                    Kind::Click(color) => {
                        json!({ "x": x, "y": y, "s": m.scale, "c": color, "t": age(m.started, fx.clicks.ms) })
                    }
                    Kind::Scroll { up } => {
                        json!({ "x": x, "y": y, "s": m.scale, "up": up, "t": age(m.started, fx.scroll.ms) })
                    }
                }
            })
            .collect();
        let trail: Vec<_> = self
            .trail
            .iter()
            .map(|(p, born)| (p.x, p.y, age(*born, fx.trail.ms)))
            .collect();
        let at = cursor().map(|(p, s)| (p.x, p.y, s));
        json!({
            "fx": fx,
            "at": at,
            "halo": self.halo_shown(now),
            "held": self.held.map(|b| self.color(b)),
            "marks": marks,
            "trail": trail,
        })
    }
}

/// Where the cursor is, in physical px, and that monitor's scaling.
fn cursor() -> Option<(POINT, f32)> {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at) }.ok()?;
    let monitor = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    Some((at, x as f32 / 96.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_gets_the_marks_without_any_window() {
        let mut fx = CursorFx::default();
        fx.set(CursorEffects::presets()[0].1);
        fx.set_stream(true);
        let now = Instant::now();
        let click = InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        };
        assert!(fx.on_input(&click, now));
        assert!(fx.render(now).unwrap());
        let state = fx.snapshot(now);
        assert_eq!(state["marks"][0]["c"], json!(fx.settings.clicks.left));
        assert_eq!(state["fx"]["clicks"]["shape"], "ring");
    }

    #[test]
    fn hidden_effects_ignore_input() {
        let mut fx = CursorFx::default();
        let (_, on) = CursorEffects::presets()[0];
        fx.set(on);
        let event = InputEvent::MouseMove { dx: 1.0, dy: 0.0 };
        assert!(!fx.on_input(&event, Instant::now()));
        fx.screen = true;
        assert!(fx.on_input(&event, Instant::now()));
    }
}
