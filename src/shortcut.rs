//! "Create desktop shortcut": Inlay.lnk on the user's desktop, opening this exe's window.

use std::path::Path;

use anyhow::{Context, Result};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{HSTRING, Interface};

pub fn create() -> Result<()> {
    let exe = std::env::current_exe().context("find own exe")?;
    let desktop = unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .context("find the desktop")?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        text.context("desktop path")?
    };
    save(&exe, &Path::new(&desktop).join("Inlay.lnk"))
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
