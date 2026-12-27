//! The window process (`--ui`): shows the app window, works on profile files itself, asks the overlay for the rest.

use crate::lang::t;
use crate::tr;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use anyhow::{Result, anyhow};
use eframe::{CreationContext, NativeOptions};
use egui::{FontData, FontDefinitions, FontFamily, IconData, ViewportBuilder, ViewportCommand};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON,
    SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::PCWSTR;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::host::{
    Command, HostView, Outcome, Reply, json_to_toml, name_problem, with_display_name,
};
use super::link::{ToOverlay, ToWindow, receive, send};
use super::pages::{self, AppUi, ICONS, SEMIBOLD};
use super::render::render_pixmap;
use crate::autostart;
use crate::dialog;
use crate::games;
use crate::overlay::{monitor_infos, running_apps};
use crate::profile::{self, Profile, css};
use crate::scene::Scene;
use crate::settings;
use crate::settings::Display;
use crate::update;
use crate::widgets::Resources;

/// Runs until the window closes or the overlay goes away.
pub fn run(profiles_dir: PathBuf) -> Result<()> {
    let mut lines = BufReader::new(std::io::stdin()).lines();
    // The overlay speaks first: without one there is nothing to edit for.
    let Some(ToWindow::Status(status)) = receive(&mut lines) else {
        tracing::warn!("--ui is started by the overlay; use --window");
        return Ok(());
    };
    let resources = Resources::load()?;
    let host = HostView {
        version: env!("CARGO_PKG_VERSION"),
        profiles: profile_names(&profiles_dir),
        active: status.active,
        previewing: status.previewing,
        monitors: monitor_infos(),
        hotkey: status.hotkey,
        hotkey_registered: status.hotkey_registered,
        default_hotkey: settings::DEFAULT_HOTKEY,
        display: status.display,
        hide_from_capture: status.hide_from_capture,
        obs_url: status.obs_url,
        show_window_at_start: status.show_window_at_start,
        language: status.language,
        start_with_windows: autostart::is_enabled(),
        screens: status.screens,
        main_monitor: status.main_monitor,
        cursor: status.cursor,
        cursor_presets: crate::cursor_style::load_saved(&settings::app_dir(&profiles_dir))
            .unwrap_or_else(|e| {
                tracing::warn!("{e:#}");
                Default::default()
            }),
    };
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Inlay")
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([960.0, 600.0])
            // Empty, or eframe puts its own icon over `set_window_icon`'s.
            .with_icon(IconData::default()),
        ..Default::default()
    };
    eframe::run_native(
        "inlay",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_fonts(system_fonts()?);
            pages::style(&cc.egui_ctx);
            set_window_icon(cc);
            let inbox = listen(lines, cc.egui_ctx.clone());
            Ok(Box::new(WindowApp {
                ui: AppUi::new(),
                host,
                profiles_dir,
                resources,
                inbox,
                waiting: VecDeque::new(),
                shown: false,
            }))
        }),
    )
    .map_err(|e| anyhow!("{e}"))
}

/// Passes overlay messages to the UI, waking it for each; a closed pipe ends the process.
fn listen(
    mut lines: impl Iterator<Item = std::io::Result<String>> + Send + 'static,
    ctx: egui::Context,
) -> Receiver<ToWindow> {
    let (sender, inbox) = mpsc::channel();
    let read = move || {
        while let Some(message) = receive(&mut lines) {
            if sender.send(message).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        tracing::info!("overlay is gone; closing the window");
        std::process::exit(0);
    };
    if let Err(e) = std::thread::Builder::new()
        .name("overlay-link".into())
        .spawn(read)
    {
        tracing::error!(error = %e, "can't read from the overlay");
    }
    inbox
}

struct WindowApp {
    ui: AppUi,
    host: HostView,
    profiles_dir: PathBuf,
    resources: Resources,
    inbox: Receiver<ToWindow>,
    /// Commands the overlay hasn't answered yet, oldest first; `None` = nobody waits for that answer.
    waiting: VecDeque<Option<Command>>,
    shown: bool,
}

impl eframe::App for WindowApp {
    /// Also runs while minimized, unlike `ui`.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(message) = self.inbox.try_recv() {
            self.on_message(ctx, message);
        }
        self.close_if_asked(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !std::mem::replace(&mut self.shown, true) {
            // eframe shows the window after this frame but doesn't raise it.
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.ui.request_close() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.host.monitors = monitor_infos();
        self.ui.show(ui, &self.host);
        let commands = self.ui.take_commands();
        let any = !commands.is_empty();
        for command in commands {
            self.run(command);
        }
        self.close_if_asked(&ctx);
        if any {
            ctx.request_repaint();
        }
    }
}

impl WindowApp {
    /// Quitting ends this process too: the overlay's exit closes the pipe.
    fn close_if_asked(&mut self, ctx: &egui::Context) {
        if !self.ui.take_close() {
            return;
        }
        if self.ui.quitting() {
            self.ask(None, ToOverlay::Quit);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn on_message(&mut self, ctx: &egui::Context, message: ToWindow) {
        match message {
            ToWindow::Status(status) => {
                self.host.active = status.active;
                self.host.previewing = status.previewing;
                self.host.hotkey = status.hotkey;
                self.host.hotkey_registered = status.hotkey_registered;
                self.host.display = status.display;
                self.host.hide_from_capture = status.hide_from_capture;
                self.host.obs_url = status.obs_url;
                self.host.show_window_at_start = status.show_window_at_start;
                self.host.language = status.language;
                self.host.screens = status.screens;
                self.host.main_monitor = status.main_monitor;
                self.host.cursor = status.cursor;
                self.refresh_profiles();
            }
            ToWindow::Reply(result) => match self.waiting.pop_front() {
                Some(Some(command)) => self.finish(command, result.map(|()| Reply::Done)),
                Some(None) => {
                    if let Err(e) = result {
                        tracing::warn!("overlay: {e}");
                    }
                }
                None => tracing::warn!("overlay answered nothing"),
            },
            ToWindow::Focus => focus(ctx),
            ToWindow::Quit => {
                focus(ctx);
                self.ui.request_quit();
            }
        }
    }

    /// Runs a command here, or passes it to the overlay; the answer reaches the UI either way.
    fn run(&mut self, command: Command) {
        let message = match &command {
            Command::Activate(name) => ToOverlay::Activate(name.clone()),
            Command::EndPreview => ToOverlay::EndPreview,
            Command::SetScreen { monitor, profile } => ToOverlay::SetScreen {
                monitor: *monitor,
                profile: profile.clone(),
            },
            Command::SetLanguage(code) => ToOverlay::SetLanguage(code.clone()),
            Command::SetHotkey(spec) => ToOverlay::SetHotkey(spec.clone()),
            Command::SetDisplay(display) => ToOverlay::SetDisplay(*display),
            Command::SetHideFromCapture(on) => ToOverlay::SetHideFromCapture(*on),
            Command::SetShowWindowAtStart(on) => ToOverlay::SetShowWindowAtStart(*on),
            Command::Preview(profile) => match json_to_toml("preview", profile) {
                Ok(text) => ToOverlay::Preview(text),
                Err(e) => return self.finish(command, Err(e)),
            },
            _ => {
                let outcome = self.run_here(&command);
                return self.finish(command, outcome);
            }
        };
        self.ask(Some(command), message);
    }

    /// Sends to the overlay. A failed write needs no handling: the reader sees the same closed pipe.
    fn ask(&mut self, command: Option<Command>, message: ToOverlay) {
        self.waiting.push_back(command);
        if let Err(e) = send(std::io::stdout(), &message) {
            tracing::debug!(error = %e, "overlay not reachable");
        }
    }

    fn finish(&mut self, command: Command, outcome: Outcome) {
        self.ui
            .on_result(command, outcome, self.host.active.as_deref());
    }

    fn run_here(&mut self, command: &Command) -> Outcome {
        match command {
            Command::Open(name) => {
                let text = self.read_profile(name)?;
                let value: toml::Value = toml::from_str(&text)
                    .map_err(|e| format!("{name}.toml is not valid TOML: {e}"))?;
                serde_json::to_value(value)
                    .map(Reply::Profile)
                    .map_err(|e| e.to_string())
            }
            Command::Save { name, profile } => {
                let text = json_to_toml(name, profile)?;
                self.build(&text)?;
                write_profile(&self.profile_path(name), &text)?;
                tracing::info!(profile = %name, "saved from the window");
                // The overlay's file watcher applies it if it's on screen.
                self.refresh_profiles();
                self.ask(None, ToOverlay::EndPreview);
                Ok(Reply::Done)
            }
            Command::Render { profile, sample } => {
                let (parsed, mut scene) = self.build(&json_to_toml("preview", profile)?)?;
                render_pixmap(&mut scene, self.dpi(parsed.monitor), *sample)
                    .map(Reply::Image)
                    .map_err(|e| format!("{e:#}"))
            }
            Command::Thumbnail(name) => {
                let (parsed, mut scene) = self.build(&self.read_profile(name)?)?;
                render_pixmap(&mut scene, self.dpi(parsed.monitor), true)
                    .map(Reply::Image)
                    .map_err(|e| format!("{e:#}"))
            }
            Command::Arrange(profile) => {
                let (parsed, mut scene) = self.build(&json_to_toml("arrange", profile)?)?;
                let placements = scene.placements();
                render_pixmap(&mut scene, self.dpi(parsed.monitor), false)
                    .map(|image| Reply::Arranged { image, placements })
                    .map_err(|e| format!("{e:#}"))
            }
            Command::Create(name) => {
                let path = self.free_profile_path(name)?;
                write_profile(&path, profile::STARTER_PROFILE)?;
                tracing::info!(profile = %name, "created from the window");
                self.refresh_profiles();
                Ok(Reply::Done)
            }
            Command::Duplicate { from, to } => {
                let text = self.read_profile(from)?;
                let path = self.free_profile_path(to)?;
                write_profile(&path, &with_display_name(&text, to))?;
                tracing::info!(%from, %to, "duplicated from the window");
                self.refresh_profiles();
                Ok(Reply::Done)
            }
            Command::Rename { from, to } => {
                let old = self.existing_profile_path(from)?;
                // Case-only renames ("fps" → "FPS") hit the same file on Windows.
                let new = if from.eq_ignore_ascii_case(to) {
                    self.profile_path(to)
                } else {
                    self.free_profile_path(to)?
                };
                let text = self.read_profile(from)?;
                std::fs::rename(&old, &new).map_err(|e| format!("rename {from} → {to}: {e}"))?;
                write_profile(&new, &with_display_name(&text, to))?;
                self.retarget_games(from, Some(to));
                let on_screens: Vec<usize> = self
                    .host
                    .screens
                    .iter()
                    .filter(|(_, p)| *p == from)
                    .filter_map(|(m, _)| m.parse().ok())
                    .collect();
                for monitor in on_screens {
                    let profile = Some(to.clone());
                    self.ask(None, ToOverlay::SetScreen { monitor, profile });
                }
                tracing::info!(%from, %to, "renamed from the window");
                self.refresh_profiles();
                if self.host.active.as_deref() == Some(from.as_str()) {
                    self.ask(None, ToOverlay::Activate(to.clone()));
                }
                Ok(Reply::Done)
            }
            Command::Delete(name) => {
                let path = self.existing_profile_path(name)?;
                if self.host.active.as_deref() == Some(name.as_str()) {
                    return Err(tr!(
                        "{} is on the overlay; show another profile first",
                        name
                    ));
                }
                std::fs::remove_file(&path).map_err(|e| format!("delete {name}.toml: {e}"))?;
                self.retarget_games(name, None);
                tracing::info!(profile = %name, "deleted from the window");
                self.refresh_profiles();
                Ok(Reply::Done)
            }
            Command::StoreCursorPreset { name, effects } => {
                let dir = settings::app_dir(&self.profiles_dir);
                self.host.cursor_presets = crate::cursor_style::store(&dir, name, *effects)
                    .map_err(|e| format!("{e:#}"))?;
                Ok(Reply::Done)
            }
            Command::SetStartWithWindows(on) => {
                autostart::set(*on).map_err(|e| format!("{e:#}"))?;
                self.host.start_with_windows = autostart::is_enabled();
                Ok(Reply::Done)
            }
            Command::SetupObs(answers) => self.setup_obs(answers),
            Command::CreateShortcut => {
                crate::shortcut::create().map_err(|e| format!("{e:#}"))?;
                Ok(Reply::Done)
            }
            // shortcut: the window waits for the reply (seconds at most); a thread if that ever grates.
            Command::CheckUpdate => {
                let release = update::latest().map_err(|e| format!("{e:#}"))?;
                Ok(Reply::Update(
                    update::newer(&release.version, env!("CARGO_PKG_VERSION"))
                        .then_some(release.version),
                ))
            }
            // An installed copy can't replace itself in Program Files: the new setup does that.
            Command::RunUpdate if profile::installed() => {
                std::process::Command::new("explorer")
                    .arg("https://github.com/NekoPoint/inlay/releases/latest")
                    .spawn()
                    .map_err(|e| format!("open the download page: {e}"))?;
                Ok(Reply::Done)
            }
            Command::RunUpdate => {
                let updater = settings::app_dir(&self.profiles_dir).join("inlay-update.exe");
                std::process::Command::new(&updater)
                    .arg("--from-app")
                    .spawn()
                    .map_err(|e| format!("start inlay-update.exe: {e}"))?;
                self.ask(None, ToOverlay::Quit);
                Ok(Reply::Done)
            }
            Command::ListGames => Ok(Reply::Games {
                games: games::load(&settings::app_dir(&self.profiles_dir)),
                running: running_apps(),
            }),
            Command::SetGame { exe, profile } => {
                let dir = settings::app_dir(&self.profiles_dir);
                let mut games = games::load(&dir);
                match profile {
                    Some(profile) => games.insert(exe.to_lowercase(), profile.clone()),
                    None => games.remove(&exe.to_lowercase()),
                };
                games::save(&dir, &games).map_err(|e| format!("{e:#}"))?;
                Ok(Reply::Done)
            }
            Command::ListStyles => Ok(Reply::Styles(read_styles(&self.styles_dir()))),
            Command::SaveStyle { name, node } => {
                self.save_style(name, node)?;
                Ok(Reply::Done)
            }
            Command::DeleteStyle(name) => {
                std::fs::remove_file(self.style_file(name)?)
                    .map_err(|e| format!("delete {name}: {e}"))?;
                let _ = std::fs::remove_file(self.style_path(name, "svg")?);
                Ok(Reply::Done)
            }
            Command::EditStyle(name) => {
                std::process::Command::new("notepad")
                    .arg(self.style_file(name)?)
                    .spawn()
                    .map_err(|e| format!("open {name}: {e}"))?;
                Ok(Reply::Done)
            }
            Command::ImportStyle => {
                let Some(path) = dialog::open_file(t("Import a style"), t("CSS style"), "css")
                else {
                    return Ok(Reply::Done);
                };
                let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let node = read_style(&path, &folder)?;
                let name = self.free_style_name(&path);
                self.save_style(&name, &node)?;
                Ok(Reply::Done)
            }
            Command::PickDrawing => {
                let Some(path) = dialog::open_file(t("Mouse drawing"), t("SVG drawing"), "svg")
                else {
                    return Ok(Reply::Drawing(None));
                };
                read_drawing(&path).map(|svg| Reply::Drawing(Some(svg)))
            }
            Command::ExportDrawing(style) => {
                use crate::profile::style::{MouseStyle, Preset};
                let preset: MouseStyle = serde_json::from_value(style.as_str().into())
                    .unwrap_or_else(|_| MouseStyle::default());
                let dir = self.styles_dir();
                std::fs::create_dir_all(&dir).map_err(|e| format!("styles folder: {e}"))?;
                let name = preset.name().replace(' ', "-").to_lowercase();
                let path = dir.join(format!("template-{name}.svg"));
                // Never over a drawing the user has already changed.
                if !path.exists() {
                    write_profile(&path, preset.svg())?;
                }
                std::process::Command::new("explorer")
                    .arg(&dir)
                    .spawn()
                    .map_err(|e| format!("open the styles folder: {e}"))?;
                Ok(Reply::Done)
            }
            Command::OpenStylesFolder => {
                let dir = self.styles_dir();
                std::fs::create_dir_all(&dir).map_err(|e| format!("styles folder: {e}"))?;
                std::process::Command::new("explorer")
                    .arg(&dir)
                    .spawn()
                    .map_err(|e| format!("open the styles folder: {e}"))?;
                Ok(Reply::Done)
            }
            Command::OpenProfilesFolder => {
                std::process::Command::new("explorer")
                    .arg(&self.profiles_dir)
                    .spawn()
                    .map_err(|e| format!("open the profiles folder: {e}"))?;
                Ok(Reply::Done)
            }
            Command::OpenLogsFolder => {
                // Dev builds log to the console, so the folder may not exist yet.
                let logs = settings::app_dir(&self.profiles_dir).join("logs");
                std::fs::create_dir_all(&logs).map_err(|e| format!("logs folder: {e}"))?;
                std::process::Command::new("explorer")
                    .arg(&logs)
                    .spawn()
                    .map_err(|e| format!("open the logs folder: {e}"))?;
                Ok(Reply::Done)
            }
            _ => unreachable!("the overlay runs the others"),
        }
    }

    /// Builds the OBS scenes, then shows the overlay as answered.
    fn setup_obs(&mut self, answers: &crate::obs::Answers) -> Outcome {
        let url = self.host.obs_url.clone().ok_or(t(
            "Another app holds the OBS port; restart Inlay and try again.",
        ))?;
        let screens: Vec<crate::obs::Screen> = answers
            .screens
            .iter()
            .filter_map(|&index| self.host.monitors.get(index))
            .map(|m| crate::obs::Screen {
                index: m.index,
                bounds: m.bounds,
            })
            .collect();
        // shortcut: the window waits for OBS (seconds at most); a thread if that ever grates.
        let made = crate::obs::server_config()
            .and_then(|(port, password)| {
                crate::obs::setup(port, &password, &url, answers, &screens)
            })
            .map_err(|e| format!("{e:#}"))?;
        // As answered: on the player's screen as well, or only in the stream.
        let display = if answers.on_screen {
            Display::Screen
        } else {
            Display::Obs
        };
        self.ask(None, ToOverlay::SetDisplay(display));
        if answers.whole_screen && answers.on_screen {
            self.ask(None, ToOverlay::SetHideFromCapture(false));
        }
        Ok(Reply::Obs(made))
    }

    /// Games follow a renamed profile and forget a deleted one.
    fn retarget_games(&self, from: &str, to: Option<&str>) {
        let dir = settings::app_dir(&self.profiles_dir);
        let mut games = games::load(&dir);
        if !games.values().any(|p| p == from) {
            return;
        }
        match to {
            Some(to) => games
                .values_mut()
                .filter(|p| *p == from)
                .for_each(|p| *p = to.to_owned()),
            None => games.retain(|_, p| p != from),
        }
        if let Err(e) = games::save(&dir, &games) {
            tracing::warn!("{e:#}");
        }
    }

    fn styles_dir(&self) -> PathBuf {
        settings::app_dir(&self.profiles_dir).join("styles")
    }

    fn style_path(&self, name: &str, extension: &str) -> Result<PathBuf, String> {
        // Names come from file listings and the name box; keep them inside the folder.
        if let Some(problem) = name_problem(name) {
            return Err(problem.to_owned());
        }
        Ok(self.styles_dir().join(format!("{name}.{extension}")))
    }

    /// The file behind a style's name: CSS, or the TOML of earlier builds.
    fn style_file(&self, name: &str) -> Result<PathBuf, String> {
        let css = self.style_path(name, "css")?;
        if css.exists() {
            Ok(css)
        } else {
            self.style_path(name, "toml")
        }
    }

    /// Writes a widget table as `styles/<name>.css`, with its mouse drawing beside it.
    fn save_style(&mut self, name: &str, node: &serde_json::Value) -> Result<(), String> {
        let path = self.style_path(name, "css")?;
        let widget = node["widget"].as_str().unwrap_or("keyboard").to_owned();
        // Fill in everything the preset sets, so the file shows every knob.
        let mut table: toml::Table =
            serde_json::from_value(node.clone()).map_err(|e| e.to_string())?;
        table.remove("widget");
        let look = full_look(&widget, &mut table)?;
        std::fs::create_dir_all(self.styles_dir()).map_err(|e| format!("styles folder: {e}"))?;
        let svg = look["svg"].as_str().filter(|s| !s.is_empty());
        let drawing = match svg {
            Some(svg) => {
                write_profile(&self.style_path(name, "svg")?, svg)?;
                Some(format!("{name}.svg"))
            }
            None => None,
        };
        let mut css = css::write(&widget, &look, drawing.as_deref());
        if let Some(base) = node["style"].as_str() {
            let selector = if widget == "mouse" { ".mouse" } else { ".key" };
            css = css.replacen(
                &format!("{selector} {{\n"),
                &format!("{selector} {{\n  --base: {base};\n"),
                1,
            );
        }
        write_profile(&path, &css)?;
        let _ = std::fs::remove_file(self.style_path(name, "toml")?);
        Ok(())
    }

    /// A style name taken from an imported file's, numbered if it is in use.
    fn free_style_name(&self, path: &Path) -> String {
        let stem: String = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    ' '
                }
            })
            .take(56)
            .collect();
        let stem = stem.trim();
        let stem = if name_problem(stem).is_some() {
            "Imported"
        } else {
            stem
        };
        std::iter::once(stem.to_owned())
            .chain((2..).map(|n| format!("{stem} {n}")))
            .find(|name| self.style_file(name).is_ok_and(|p| !p.exists()))
            .unwrap_or_default()
    }

    /// The same checks the overlay runs on load.
    fn build(&self, text: &str) -> Result<(Profile, Scene), String> {
        let parsed = Profile::parse(text).map_err(|e| format!("{e:#}"))?;
        let scene = Scene::build(&parsed, &self.resources).map_err(|e| format!("{e:#}"))?;
        Ok((parsed, scene))
    }

    /// Display scaling of the profile's monitor, for sharp offscreen renders.
    fn dpi(&self, monitor: usize) -> f32 {
        self.host
            .monitors
            .get(monitor)
            .or(self.host.monitors.first())
            .map_or(1.0, |m| m.scale)
    }

    fn refresh_profiles(&mut self) {
        self.host.profiles = profile_names(&self.profiles_dir);
    }

    fn profile_path(&self, name: &str) -> PathBuf {
        self.profiles_dir.join(format!("{name}.toml"))
    }

    fn existing_profile_path(&self, name: &str) -> Result<PathBuf, String> {
        let path = self.profile_path(name);
        path.is_file()
            .then_some(path)
            .ok_or_else(|| format!("profile {name:?} not found"))
    }

    /// Path for a new profile; refuses names already taken (case-insensitive, like Windows).
    fn free_profile_path(&self, name: &str) -> Result<PathBuf, String> {
        let path = self.profile_path(name);
        if path.exists() {
            return Err(format!("a profile named {name:?} already exists"));
        }
        Ok(path)
    }

    fn read_profile(&self, name: &str) -> Result<String, String> {
        std::fs::read_to_string(self.existing_profile_path(name)?)
            .map_err(|e| format!("read {name}.toml: {e}"))
    }
}

fn focus(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

fn profile_names(dir: &Path) -> Vec<String> {
    profile::list_profiles(dir)
        .iter()
        .map(|p| profile::display_name(p))
        .collect()
}

fn read_styles(dir: &Path) -> Vec<(String, Result<serde_json::Value, String>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let kind = path.extension()?.to_str()?.to_lowercase();
            if kind != "css" && kind != "toml" {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_owned();
            Some((name, read_style(&path, dir)))
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// A style file as a widget table; a CSS drawing is looked up in `folder`.
fn read_style(path: &Path, folder: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
    {
        let value: toml::Value = toml::from_str(&text).map_err(|e| e.to_string())?;
        return serde_json::to_value(value).map_err(|e| e.to_string());
    }
    css::parse(&text, |file| read_drawing(&folder.join(file)))
}

/// An SVG that the mouse widget can actually be built from.
fn read_drawing(path: &Path) -> Result<String, String> {
    let fail = |e: String| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        format!("{name}: {e}")
    };
    let size = std::fs::metadata(path)
        .map_err(|e| fail(e.to_string()))?
        .len();
    if size > 256 * 1024 {
        return Err(fail("the drawing is over 256 KB".into()));
    }
    let svg = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
    crate::widgets::mouse::MouseWidget::new(&svg, Default::default(), Default::default())
        .map_err(|e| fail(format!("{e:#}")))?;
    Ok(svg)
}

/// The preset's options with the table's on top, as the CSS writer wants them.
fn full_look(widget: &str, table: &mut toml::Table) -> Result<serde_json::Value, String> {
    use crate::profile::style::{KeyboardStyle, MouseStyle, take};
    if widget == "mouse" {
        let (_, look) = take::<MouseStyle>(table).map_err(|e| format!("{e:#}"))?;
        serde_json::to_value(look).map_err(|e| e.to_string())
    } else {
        let (_, look) = take::<KeyboardStyle>(table).map_err(|e| format!("{e:#}"))?;
        serde_json::to_value(look).map_err(|e| e.to_string())
    }
}

fn write_profile(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        format!("write {name}: {e}")
    })
}

/// The exe's own icon (resource 1); eframe only takes pixels.
fn set_window_icon(cc: &CreationContext) {
    let Ok(RawWindowHandle::Win32(handle)) = cc.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as _);
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            let resource = PCWSTR(1 as _);
            if let Ok(icon) = LoadImageW(
                Some(module.into()),
                resource,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            ) {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}

/// Segoe UI for text, Segoe UI Symbol for arrows and marks, Consolas for code.
pub(super) fn system_fonts() -> Result<FontDefinitions> {
    let dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");
    let mut fonts = FontDefinitions::empty();
    let mut load = |name: &str, file: &str| match std::fs::read(dir.join(file)) {
        Ok(bytes) => {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            true
        }
        Err(e) => {
            tracing::warn!(font = file, error = %e, "font missing");
            false
        }
    };
    let text = load("segoe", "segoeui.ttf");
    let semibold = load("segoe-semibold", "seguisb.ttf");
    // Windows 11 ships Segoe Fluent Icons; Windows 10 has the same code points in MDL2.
    let icons = load("icons", "SegoeIcons.ttf") || load("icons", "segmdl2.ttf");
    let symbols = load("symbols", "seguisym.ttf");
    let mono = load("consolas", "consola.ttf");
    if !text && !symbols && !mono {
        return Err(anyhow!("no usable font in {}", dir.display()));
    }
    let pick = |list: &[(bool, &str)]| -> Vec<String> {
        list.iter()
            .filter(|(ok, _)| *ok)
            .map(|(_, n)| (*n).to_owned())
            .collect()
    };
    fonts.families.insert(
        FontFamily::Proportional,
        pick(&[(text, "segoe"), (icons, "icons"), (symbols, "symbols")]),
    );
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        pick(&[
            (semibold, "segoe-semibold"),
            (text, "segoe"),
            (icons, "icons"),
            (symbols, "symbols"),
        ]),
    );
    fonts.families.insert(
        FontFamily::Name(ICONS.into()),
        pick(&[(icons, "icons"), (symbols, "symbols"), (text, "segoe")]),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        pick(&[(mono, "consolas"), (text, "segoe"), (symbols, "symbols")]),
    );
    if fonts.families[&FontFamily::Proportional].is_empty() {
        let fallback = fonts.families[&FontFamily::Monospace].clone();
        fonts.families.insert(FontFamily::Proportional, fallback);
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_style_comes_back_from_its_css_file() {
        let node = serde_json::json!({
            "widget": "keyboard", "style": "neon", "shape": "custom",
            "points": [[0, 0], [100, 0], [50, 100]], "key_color_2": [9, 9, 9],
        });
        let mut table: toml::Table = serde_json::from_value(node).unwrap();
        table.remove("widget");
        let look = full_look("keyboard", &mut table).unwrap();
        let dir = std::env::temp_dir().join(format!("inlay_styles_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Mine.css"), css::write("keyboard", &look, None)).unwrap();
        std::fs::write(dir.join("Broken.css"), ".key { colour: red }").unwrap();
        std::fs::write(dir.join("template.svg"), "<svg/>").unwrap();

        let files = read_styles(&dir);
        assert_eq!(files.len(), 2, "the drawing isn't a style");
        assert!(files[0].1.as_ref().unwrap_err().contains("colour"));
        let back = files[1].1.as_ref().unwrap();
        assert_eq!(back["shape"], "custom");
        assert_eq!(back["points"][2], serde_json::json!([50.0, 100.0]));
        assert_eq!(back["key_color_2"], serde_json::json!([9, 9, 9, 255]));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
