//! First start of an installed copy: brings the data of the portable copy used before into
//! `%APPDATA%\Inlay`. The old folder is left as it is.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};

use crate::{autostart, profile, shortcut};

/// Written once the old data was looked for; holds where it came from.
const DONE: &str = "imported.txt";
const FILES: [&str; 4] = [
    "settings.toml",
    "state.toml",
    "games.toml",
    "cursor-presets.toml",
];
const FOLDERS: [&str; 2] = ["profiles", "styles"];

pub fn run(data: &Path) -> Result<()> {
    if data.join(DONE).exists() {
        return Ok(());
    }
    let source = newest(candidates());
    if let Some(source) = &source {
        copy(source, data)?;
        tracing::info!(?source, "brought over the data of the earlier copy");
    }
    let note = source.map_or_else(String::new, |s| s.display().to_string());
    std::fs::create_dir_all(data).context("create the data folder")?;
    std::fs::write(data.join(DONE), note).context(DONE)
}

/// Where a portable copy may be: what the shortcut and autostart run, and unpacked downloads.
fn candidates() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = [
        shortcut::desktop()
            .ok()
            .and_then(|d| shortcut::target(&d.join("Inlay.lnk"))),
        autostart::entry(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|exe| exe.parent().map(Path::to_path_buf))
    .collect();
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    for folder in ["Downloads", "Desktop", "Documents"] {
        let entries = home
            .iter()
            .filter_map(|h| std::fs::read_dir(h.join(folder)).ok())
            .flatten()
            .flatten();
        dirs.extend(entries.map(|e| e.path()).filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            let name = name.to_lowercase();
            name.contains("inlay") || name.contains("overlay")
        }));
    }
    dirs
}

/// The one used last, among folders that hold profiles and aren't installed copies.
fn newest(dirs: Vec<PathBuf>) -> Option<PathBuf> {
    dirs.into_iter()
        .filter(|d| !d.join(profile::INSTALLED_MARKER).exists())
        .filter_map(|d| {
            let profiles = files(&d.join("profiles"));
            if !profiles
                .iter()
                .any(|p| p.extension().is_some_and(|e| e == "toml"))
            {
                return None;
            }
            let used = profiles
                .into_iter()
                .chain([d.join("state.toml")])
                .filter_map(|f| f.metadata().and_then(|m| m.modified()).ok())
                .max()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some((used, d))
        })
        .max()
        .map(|(_, d)| d)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect()
}

/// Nothing made yet but what the first start writes by itself.
fn untouched(data: &Path) -> bool {
    files(&data.join("styles")).is_empty()
        && !data.join("games.toml").exists()
        && !data.join("cursor-presets.toml").exists()
        && files(&data.join("profiles")).iter().all(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            std::fs::read_to_string(p).is_ok_and(|text| profile::is_builtin(&name, &text))
        })
}

/// Replaces only an untouched folder's files; otherwise adds what is missing.
fn copy(source: &Path, data: &Path) -> Result<()> {
    let replace = untouched(data);
    let in_folders = FOLDERS.iter().flat_map(|f| files(&source.join(f)));
    let loose = FILES.iter().map(|f| source.join(f)).filter(|p| p.is_file());
    for from in in_folders.chain(loose) {
        let relative = from
            .strip_prefix(source)
            .context("path inside the source")?;
        let to = data.join(relative);
        if replace || !to.exists() {
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir).with_context(|| format!("create {dir:?}"))?;
            }
            std::fs::copy(&from, &to).with_context(|| format!("copy {from:?}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, file: &str, text: &str) {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }

    fn read(dir: &Path, file: &str) -> String {
        std::fs::read_to_string(dir.join(file)).unwrap()
    }

    #[test]
    fn old_data_replaces_a_fresh_start_but_never_the_users_work() {
        let root = std::env::temp_dir().join(format!("inlay_import_{}", std::process::id()));
        let (old, data) = (root.join("old"), root.join("data"));
        write(&old, "profiles/default.toml", "old");
        write(&old, "styles/a.css", "css");
        write(&old, "state.toml", "old state");
        write(&data, "profiles/default.toml", profile::BUILTIN_DEFAULT);
        write(&data, "state.toml", "fresh");
        assert_eq!(
            newest(vec![data.join("none"), old.clone()]),
            Some(old.clone())
        );

        copy(&old, &data).unwrap();
        assert_eq!(read(&data, "profiles/default.toml"), "old");
        assert_eq!(read(&data, "styles/a.css"), "css");
        assert_eq!(read(&data, "state.toml"), "old state");

        write(&data, "profiles/default.toml", "mine");
        write(&old, "profiles/b.toml", "b");
        copy(&old, &data).unwrap();
        assert_eq!(read(&data, "profiles/default.toml"), "mine");
        assert_eq!(read(&data, "profiles/b.toml"), "b");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "looks at this PC"]
    fn where_from() {
        println!("{:?}", newest(candidates()));
    }
}
