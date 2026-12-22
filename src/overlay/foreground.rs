//! Foreground watcher: re-asserts topmost when another window comes forward (games often grab the top),
//! and warns once per app when an elevated (admin) app is focused but the overlay isn't elevated.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MENUPOPUPSTART, EnumWindows, GetWindowTextLengthW,
    GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, WINEVENT_OUTOFCONTEXT,
};
use windows::core::{BOOL, PWSTR};

static OVERLAY: AtomicIsize = AtomicIsize::new(0);
static FRONT_APP: Mutex<Option<String>> = Mutex::new(None);
/// Overlay windows of the other screens, kept on top like the main one.
static EXTRA: Mutex<Vec<isize>> = Mutex::new(Vec::new());

pub fn keep_on_top(windows: Vec<HWND>) {
    if let Ok(mut extra) = EXTRA.lock() {
        *extra = windows.iter().map(|w| w.0 as isize).collect();
    }
}

/// Exe name (lower case) of the app that came forward since the last call.
pub fn take_front_app() -> Option<String> {
    FRONT_APP.lock().ok()?.take()
}

/// Exe names of the apps that have a window open, for the per-game profile list.
pub fn running_apps() -> Vec<String> {
    unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(window).as_bool()
                && GetWindowTextLengthW(window) > 0
                && !is_own_window(window)
                && let Some(name) = window_app(window)
            {
                (*(list.0 as *mut Vec<String>)).push(name);
            }
        }
        true.into()
    }
    let mut list: Vec<String> = Vec::new();
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&mut list as *mut _ as isize)) };
    list.sort();
    list.dedup();
    list.retain(|n| {
        !matches!(
            n.as_str(),
            "explorer.exe" | "inlay.exe" | "inlay-window.exe" | "textinputhost.exe"
        )
    });
    list
}

fn window_app(window: HWND) -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    (pid != 0)
        .then(|| process_name(pid))
        .flatten()
        .map(|n| n.to_lowercase())
}

thread_local! {
    static SELF_ELEVATED: bool = process_elevated(None).unwrap_or(false);
    static WARNED: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
}

/// Active while alive; must be created on the thread that runs the message loop.
pub struct ForegroundWatcher {
    hook: HWINEVENTHOOK,
    /// Our own popup menus (the tray menu).
    menu_hook: HWINEVENTHOOK,
}

impl ForegroundWatcher {
    pub fn install(overlay: HWND) -> Option<Self> {
        OVERLAY.store(overlay.0 as isize, Ordering::Relaxed);
        if !SELF_ELEVATED.with(|e| *e) {
            tracing::info!(
                "not running as administrator: input from games running as admin won't reach the overlay"
            );
        }
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            tracing::warn!("foreground hook failed; overlay may fall behind fullscreen apps");
            return None;
        }
        let menu_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MENUPOPUPSTART,
                EVENT_SYSTEM_MENUPOPUPSTART,
                None,
                Some(on_menu_popup),
                GetCurrentProcessId(),
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if menu_hook.is_invalid() {
            tracing::warn!("menu hook failed; the tray menu may open behind the taskbar");
        }
        Some(Self { hook, menu_hook })
    }
}

impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.hook);
            if !self.menu_hook.is_invalid() {
                let _ = UnhookWinEvent(self.menu_hook);
            }
        }
        OVERLAY.store(0, Ordering::Relaxed);
    }
}

unsafe extern "system" fn on_foreground(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let overlay = HWND(OVERLAY.load(Ordering::Relaxed) as *mut _);
    // Our own windows (the tray menu's) come forward too; raising the overlay then would cover the menu.
    if !overlay.is_invalid() && overlay != window && !is_own_window(window) {
        let extra = EXTRA.lock().map(|e| e.clone()).unwrap_or_default();
        for window in [overlay]
            .into_iter()
            .chain(extra.into_iter().map(|w| HWND(w as *mut _)))
        {
            unsafe {
                let _ = SetWindowPos(
                    window,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
    warn_if_elevated(window);
    // Inlay's own windows don't count: opening the app window mustn't switch profiles.
    if let Some(name) = window_app(window).filter(|n| n != "inlay.exe" && n != "inlay-window.exe")
        && let Ok(mut front) = FRONT_APP.lock()
    {
        *front = Some(name);
    }
}

/// A tray menu opened while another app keeps the foreground lands under the topmost taskbar;
/// lifting the menu itself to the top works whether or not our foreground request was granted.
unsafe extern "system" fn on_menu_popup(
    _: HWINEVENTHOOK,
    _: u32,
    menu: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    unsafe {
        let _ = SetWindowPos(
            menu,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn is_own_window(window: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

fn warn_if_elevated(window: HWND) {
    if SELF_ELEVATED.with(|e| *e) {
        return;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    if pid == 0 || WARNED.with(|w| w.borrow().contains(&pid)) {
        return;
    }
    if process_elevated(Some(pid)) == Some(true) {
        WARNED.with(|w| w.borrow_mut().insert(pid));
        let name = process_name(pid).unwrap_or_else(|| format!("pid {pid}"));
        tracing::warn!(
            app = %name,
            "focused app runs as administrator; Windows won't send its input to this overlay. Run Inlay as administrator to show it."
        );
    }
}

/// Elevation of `pid`, or of this process when `None`.
fn process_elevated(pid: Option<u32>) -> Option<bool> {
    unsafe {
        let process = match pid {
            Some(pid) => OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?,
            None => GetCurrentProcess(),
        };
        let result = token_elevated(process);
        if pid.is_some() {
            let _ = CloseHandle(process);
        }
        result
    }
}

unsafe fn token_elevated(process: HANDLE) -> Option<bool> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let mut elevation = TOKEN_ELEVATION::default();
        let mut len = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        let _ = CloseHandle(token);
        ok.ok()?;
        Some(elevation.TokenIsElevated != 0)
    }
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_elevation_is_readable() {
        assert!(process_elevated(None).is_some());
        assert!(process_name(std::process::id()).is_some_and(|n| n.ends_with(".exe")));
    }
}
