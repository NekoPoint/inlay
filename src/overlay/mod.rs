//! The click-through, always-on-top overlay window and pixel presentation.

mod browser;
mod foreground;
mod present;
mod window;

pub use browser::BrowserSource;
pub use foreground::{ForegroundWatcher, keep_on_top, running_apps, take_front_app};
pub use window::{
    MonitorInfo, OverlayWindow, monitor_infos, pass_on_focus, request_open_window,
    take_display_changed, take_open_window_requested,
};
