//! `inlay-update.exe`: brings the Inlay next to it up to the latest release, keeping profiles and settings.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../update.rs"]
mod update;

use std::time::{Duration, Instant};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MESSAGEBOX_STYLE,
    MessageBoxW,
};
use windows::core::{HSTRING, w};

const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Started by the app's own button: it already asked, and is quitting.
    let from_app = args.iter().any(|a| a == "--from-app");
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    else {
        return;
    };

    let started = Instant::now();
    while inlay_running() {
        if !from_app {
            say(
                "Close Inlay first (tray icon → Quit), then run the update again.",
                MB_ICONINFORMATION,
            );
            return;
        }
        if started.elapsed() > Duration::from_secs(30) {
            say("Inlay didn't close; nothing was changed.", MB_ICONERROR);
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    let result = update::latest().and_then(|release| {
        if !update::newer(&release.version, CURRENT) {
            say(&format!("Inlay {CURRENT} is the latest version."), MB_ICONINFORMATION);
            return Ok(false);
        }
        let question = format!(
            "Inlay {} is available (you have {CURRENT}). Update now?\n\nProfiles, styles and settings stay.",
            release.version
        );
        if !from_app && !ask(&question) {
            return Ok(false);
        }
        update::install(&release, &dir, CURRENT).map(|()| true)
    });
    let updated = match result {
        Ok(updated) => updated,
        Err(e) => {
            say(
                &format!("The update failed; Inlay is unchanged.\n\n{e:#}"),
                MB_ICONERROR,
            );
            false
        }
    };
    // After the button, bring Inlay back whether or not the update worked.
    if (updated || from_app)
        && let Err(e) = std::process::Command::new(dir.join("inlay.exe"))
            .arg("--window")
            .spawn()
    {
        say(&format!("Start Inlay by hand: {e}"), MB_ICONERROR);
    }
}

fn inlay_running() -> bool {
    // The overlay's single-instance lock (see instance.rs).
    match unsafe {
        OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            false,
            w!("Local\\OverlayInput.SingleInstance"),
        )
    } {
        Ok(handle) => {
            let _ = unsafe { CloseHandle(handle) };
            true
        }
        Err(_) => false,
    }
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Inlay update"), style) == IDYES }
}

fn say(text: &str, icon: MESSAGEBOX_STYLE) {
    message(text, MB_OK | icon);
}

fn ask(text: &str) -> bool {
    message(text, MB_YESNO | MB_ICONQUESTION)
}
