//! Native dialogs for the few moments the overlay must ask before going on.

use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// Error with an OK button. Blocks until closed.
pub fn error(title: &str, text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

/// Warning with Yes / No buttons; true for Yes. Blocks until answered.
pub fn ask_yes_no(title: &str, text: &str) -> bool {
    let answer = unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_YESNO | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    answer == IDYES
}

/// The system "Open file" box for one extension; `None` if it was closed.
pub fn open_file(title: &str, kind: &str, extension: &str) -> Option<std::path::PathBuf> {
    let filter: Vec<u16> = format!("{kind} (*.{extension})\0*.{extension}\0\0")
        .encode_utf16()
        .collect();
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut file = [0u16; 1024];
    let mut request = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        // NOCHANGEDIR: relative paths in the app must keep meaning the same.
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut request) }
        .as_bool()
        .then(|| {
            let end = file.iter().position(|c| *c == 0).unwrap_or(0);
            std::path::PathBuf::from(String::from_utf16_lossy(&file[..end]))
        })
}
