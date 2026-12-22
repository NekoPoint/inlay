//! Updates from the GitHub releases, shared by the app's button and `inlay-update.exe`. Uses the
//! `curl`, `tar` and `certutil` that ship with Windows. Only the release's own program files are
//! replaced; profiles, styles and settings are never written, and are copied to `backups/` first.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

const LATEST: &str = "https://api.github.com/repos/NekoPoint/inlay/releases/latest";
const DOWNLOADS: &str = "https://github.com/NekoPoint/inlay/releases/download/";
/// The files a release may replace.
const PROGRAM: [&str; 5] = [
    "inlay.exe",
    "inlay-update.exe",
    "LICENSE-MIT",
    "LICENSE-VPSL",
    "THIRD_PARTY_LICENSES.html",
];
const USER_DATA: [&str; 5] = [
    "profiles",
    "styles",
    "settings.toml",
    "state.toml",
    "games.toml",
];
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, PartialEq)]
pub struct Release {
    /// Without the leading `v`.
    pub version: String,
    url: String,
    sha256: String,
}

pub fn latest() -> Result<Release> {
    let json = run(curl().args(["--max-time", "15", LATEST]))
        .context("can't reach GitHub; check the internet connection")?;
    parse(&json)
}

fn parse(json: &str) -> Result<Release> {
    let release: serde_json::Value = serde_json::from_str(json).context("unreadable reply")?;
    let version = release["tag_name"]
        .as_str()
        .context("no release found")?
        .trim_start_matches('v')
        .to_owned();
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| {
            a["name"]
                .as_str()
                .is_some_and(|n| n.ends_with("-windows-x64.zip"))
        })
        .context("the release has no Windows zip")?;
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    ensure!(url.starts_with(DOWNLOADS), "unexpected download address");
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .context("the release has no checksum")?;
    Ok(Release {
        version,
        url: url.to_owned(),
        sha256: sha256.to_lowercase(),
    })
}

/// `a.b.c` compared number by number.
pub fn newer(candidate: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parts(candidate) > parts(current)
}

/// Downloads `release`, checks it, and replaces the program in `dir`.
pub fn install(release: &Release, dir: &Path, current: &str) -> Result<()> {
    let work = std::env::temp_dir().join(format!("inlay-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let unpacked = work.join("new");
    std::fs::create_dir_all(&unpacked).context("temporary folder")?;
    let result = (|| {
        let zip = work.join("release.zip");
        run(curl()
            .args(["--max-time", "300", "-o"])
            .arg(&zip)
            .arg(&release.url))
        .context("download failed")?;
        unpack(&zip, &release.sha256, &unpacked)?;
        apply(&unpacked, dir, current)
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Checks the zip against the release's checksum, then unpacks it.
fn unpack(zip: &Path, sha256: &str, into: &Path) -> Result<()> {
    let hashed = run(system("certutil.exe")
        .arg("-hashfile")
        .arg(zip)
        .arg("SHA256"))?;
    ensure!(
        hashed
            .lines()
            .any(|l| l.trim().replace(' ', "").to_lowercase() == sha256),
        "the download is damaged (checksum differs)"
    );
    run(system("tar.exe").arg("-xf").arg(zip).arg("-C").arg(into)).context("unpack failed")?;
    Ok(())
}

fn apply(unpacked: &Path, dir: &Path, current: &str) -> Result<()> {
    ensure!(
        unpacked.join("inlay.exe").is_file(),
        "the zip has no inlay.exe"
    );
    let backup = dir.join("backups").join(current);
    for name in USER_DATA {
        copy_tree(&dir.join(name), &backup.join(name)).context("back up your settings")?;
    }
    let mut replaced: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = PROGRAM.iter().try_for_each(|name| {
        let (from, to) = (unpacked.join(name), dir.join(name));
        if !from.is_file() {
            return Ok(());
        }
        // A running exe can't be overwritten, but it can be renamed.
        let old = if to.exists() {
            let old = dir.join(format!("{name}.old"));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&to, &old).with_context(|| format!("replace {name}"))?;
            Some(old)
        } else {
            None
        };
        replaced.push((to.clone(), old));
        std::fs::copy(&from, &to)
            .map(drop)
            .with_context(|| format!("write {name}"))
    });
    if result.is_err() {
        for (to, old) in replaced {
            let _ = std::fs::remove_file(&to);
            if let Some(old) = old {
                let _ = std::fs::rename(old, to);
            }
        }
    }
    result
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if from.is_file() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// A tool from System32, by full path, without a console window.
fn system(tool: &str) -> Command {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut command = Command::new(Path::new(&root).join("System32").join(tool));
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn curl() -> Command {
    let mut command = system("curl.exe");
    command.args(["-fsSL", "--proto", "=https", "-A", "inlay-updater"]);
    command
}

fn run(command: &mut Command) -> Result<String> {
    let out = command.output().context("start a Windows tool")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0.0", "0.3.0"));
        assert!(!newer("0.3.0", "0.3.0"));
        assert!(!newer("0.2.1", "0.3.0"));
    }

    #[test]
    fn a_release_needs_our_address_and_a_checksum() {
        let json = |url: &str, digest: &str| {
            format!(
                r#"{{"tag_name":"v9.0.0","assets":[{{"name":"inlay-v9.0.0-windows-x64.zip",
                "browser_download_url":"{url}","digest":{digest}}}]}}"#
            )
        };
        let good = format!("{DOWNLOADS}v9.0.0/inlay-v9.0.0-windows-x64.zip");
        assert_eq!(parse(&json(&good, "\"sha256:AB\"")).unwrap().sha256, "ab");
        assert!(parse(&json("https://example.com/x.zip", "\"sha256:AB\"")).is_err());
        assert!(parse(&json(&good, "null")).is_err());
    }

    #[test]
    fn only_a_zip_with_the_right_checksum_is_unpacked() {
        let root = std::env::temp_dir().join(format!("inlay_unpack_{}", std::process::id()));
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(root.join("inlay.exe"), "new").unwrap();
        let zip = root.join("r.zip");
        run(system("tar.exe")
            .args(["-a", "-cf"])
            .arg(&zip)
            .arg("-C")
            .arg(&root)
            .arg("inlay.exe"))
        .unwrap();
        assert!(unpack(&zip, "00", &out).is_err());
        assert!(!out.join("inlay.exe").exists());
        let hash = run(system("certutil.exe")
            .arg("-hashfile")
            .arg(&zip)
            .arg("SHA256"))
        .unwrap();
        let hash = hash
            .lines()
            .nth(1)
            .unwrap()
            .replace(' ', "")
            .trim()
            .to_lowercase();
        unpack(&zip, &hash, &out).unwrap();
        assert_eq!(
            std::fs::read_to_string(out.join("inlay.exe")).unwrap(),
            "new"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn the_latest_release_reads() {
        let release = latest().unwrap();
        assert!(!release.version.is_empty(), "{release:?}");
    }

    #[test]
    fn updating_replaces_the_program_and_keeps_the_rest() {
        let root = std::env::temp_dir().join(format!("inlay_apply_{}", std::process::id()));
        let (new, app) = (root.join("new"), root.join("app"));
        std::fs::create_dir_all(&new).unwrap();
        std::fs::create_dir_all(app.join("profiles")).unwrap();
        std::fs::write(app.join("inlay.exe"), "old").unwrap();
        std::fs::write(app.join("profiles/mine.toml"), "keep").unwrap();
        std::fs::write(new.join("inlay.exe"), "new").unwrap();
        // Not a program file: a release can't write it.
        std::fs::write(new.join("settings.toml"), "evil").unwrap();

        apply(&new, &app, "0.3.0").unwrap();

        let read = |p: &str| std::fs::read_to_string(app.join(p)).unwrap();
        assert_eq!(read("inlay.exe"), "new");
        assert_eq!(read("inlay.exe.old"), "old");
        assert_eq!(read("profiles/mine.toml"), "keep");
        assert_eq!(read("backups/0.3.0/profiles/mine.toml"), "keep");
        assert!(!app.join("settings.toml").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
