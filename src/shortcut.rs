//! "Create desktop shortcut": Inlay.lnk on the user's desktop, opening this exe's window.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{HSTRING, Interface};

pub fn create() -> Result<()> {
    let exe = crate::profile::main_exe().context("find own exe")?;
    save(&exe, &desktop()?.join("Inlay.lnk"))
}

pub fn desktop() -> Result<PathBuf> {
    let text = unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .context("find the desktop")?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        text.context("desktop path")?
    };
    Ok(text.into())
}

/// The exe a .lnk runs; `None` if there is no such link.
pub fn target(link: &Path) -> Option<PathBuf> {
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let result = (|| unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell
            .cast::<IPersistFile>()?
            .Load(&HSTRING::from(link), STGM_READ)?;
        let mut path = [0u16; 260];
        shell.GetPath(&mut path, std::ptr::null_mut(), 0)?;
        let len = path.iter().position(|c| *c == 0).unwrap_or(0);
        windows::core::Result::Ok(PathBuf::from(String::from_utf16_lossy(&path[..len])))
    })();
    if init.is_ok() {
        unsafe { CoUninitialize() };
    }
    result.ok().filter(|p| !p.as_os_str().is_empty())
}

fn save(exe: &Path, link: &Path) -> Result<()> {
    // The window thread usually has COM already; only balance an init that succeeded.
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let result = (|| unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(exe))?;
        shell.SetArguments(&HSTRING::from("--window"))?;
        if let Some(dir) = exe.parent() {
            shell.SetWorkingDirectory(&HSTRING::from(dir))?;
        }
        shell
            .cast::<IPersistFile>()?
            .Save(&HSTRING::from(link), true)
    })();
    if init.is_ok() {
        unsafe { CoUninitialize() };
    }
    result.with_context(|| format!("write {}", link.display()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes_a_shell_link() {
        let link = std::env::temp_dir().join(format!("inlay-test-{}.lnk", std::process::id()));
        super::save(&std::env::current_exe().unwrap(), &link).unwrap();
        // Every .lnk starts with its header size, 0x4C.
        assert_eq!(std::fs::read(&link).unwrap()[0], 0x4C);
        std::fs::remove_file(link).unwrap();
    }
}
