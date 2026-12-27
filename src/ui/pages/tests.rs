//! Headless egui frames: pages draw, clicks ask for the right commands, opening changes nothing.

use super::*;
use crate::ui::process::system_fonts;
use egui::Vec2;

pub(super) fn host(profiles: &[&str]) -> HostView {
    HostView {
        version: "test",
        profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
        active: profiles.first().map(|p| (*p).to_owned()),
        previewing: false,
        monitors: crate::overlay::monitor_infos(),
        hotkey: "Ctrl+Alt+F12".into(),
        hotkey_registered: true,
        default_hotkey: "Ctrl+Alt+F12",
        display: crate::settings::Display::Screen,
        hide_from_capture: false,
        obs_url: Some("http://127.0.0.1:7381/".into()),
        show_window_at_start: false,
        language: "en".into(),
        start_with_windows: false,
        screens: Default::default(),
        main_monitor: 0,
        cursor: Default::default(),
        cursor_presets: Default::default(),
    }
}

/// Runs frames without a window; answers `Open` with `file`, everything else with `Done`.
fn frames(ui_state: &mut AppUi, host: &HostView, text: &str, count: usize) -> Vec<Command> {
    let ctx = context();
    let mut seen = Vec::new();
    for _ in 0..count {
        seen.extend(frame(&ctx, ui_state, host, text, Vec::new()));
    }
    seen
}

pub(super) fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(system_fonts().unwrap());
    style(&ctx);
    ctx
}

fn frame(
    ctx: &egui::Context,
    ui_state: &mut AppUi,
    host: &HostView,
    text: &str,
    events: Vec<egui::Event>,
) -> Vec<Command> {
    let mut output = run(ctx, ui_state, host, events, (1600.0, 1000.0));
    output.textures_delta.clear();
    ui_state.take_commands_answered(text, host)
}

/// One frame at a logical window size; commands are left queued.
pub(super) fn run(
    ctx: &egui::Context,
    ui_state: &mut AppUi,
    host: &HostView,
    events: Vec<egui::Event>,
    size: (f32, f32),
) -> egui::FullOutput {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(size.0, size.1),
        )),
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| ui_state.show(ui, host))
}

impl AppUi {
    /// Answers `Open` with `text`, everything else with `Done`.
    pub(super) fn take_commands_answered(&mut self, text: &str, host: &HostView) -> Vec<Command> {
        let mut seen = Vec::new();
        for command in self.take_commands() {
            let outcome = match &command {
                Command::Open(_) => {
                    let value: toml::Value = toml::from_str(text).unwrap();
                    Ok(Reply::Profile(serde_json::to_value(value).unwrap()))
                }
                Command::Render { profile, sample } => render(profile, *sample),
                Command::Arrange(profile) => arrange(profile),
                Command::Thumbnail(_) => {
                    let value: toml::Value = toml::from_str(text).unwrap();
                    render(&serde_json::to_value(value).unwrap(), true)
                }
                _ => Ok(Reply::Done),
            };
            seen.push(command.clone());
            self.on_result(command, outcome, host.active.as_deref());
        }
        seen
    }
}

fn scene(profile: &serde_json::Value) -> Result<crate::scene::Scene, String> {
    let text = crate::ui::host::json_to_toml("preview", profile)?;
    let parsed = crate::profile::Profile::parse(&text).map_err(|e| format!("{e:#}"))?;
    let resources = crate::widgets::Resources::load().map_err(|e| format!("{e:#}"))?;
    crate::scene::Scene::build(&parsed, &resources).map_err(|e| format!("{e:#}"))
}

/// What the window process answers to `Command::Render`.
fn render(profile: &serde_json::Value, sample: bool) -> Outcome {
    crate::ui::render::render_pixmap(&mut scene(profile)?, 1.0, sample)
        .map(Reply::Image)
        .map_err(|e| format!("{e:#}"))
}

/// What the window process answers to `Command::Arrange`.
fn arrange(profile: &serde_json::Value) -> Outcome {
    let mut scene = scene(profile)?;
    let placements = scene.placements();
    crate::ui::render::render_pixmap(&mut scene, 1.0, false)
        .map(|image| Reply::Arranged { image, placements })
        .map_err(|e| format!("{e:#}"))
}

/// A real egui click: hover, press and release in their own frames.
fn click(
    ctx: &egui::Context,
    ui_state: &mut AppUi,
    host: &HostView,
    text: &str,
    pos: egui::Pos2,
) -> Vec<Command> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut seen = Vec::new();
    for events in [
        vec![egui::Event::PointerMoved(pos)],
        vec![button(true)],
        vec![button(false)],
        Vec::new(),
    ] {
        seen.extend(frame(ctx, ui_state, host, text, events));
    }
    seen
}

/// Clicks down a column of the page; what the page asked for, wherever its controls are.
fn commands_down_column(page: Page, x: f32) -> Vec<Command> {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host(&["default"]);
    let mut seen = Vec::new();
    for y in (0..900).step_by(8) {
        let ctx = context();
        let mut state = AppUi::new();
        state.page = page;
        frame(&ctx, &mut state, &host, &text, Vec::new());
        seen.extend(click(
            &ctx,
            &mut state,
            &host,
            &text,
            egui::pos2(x, y as f32),
        ));
    }
    seen
}

#[test]
fn opening_a_profile_changes_nothing() {
    // No opacity: the slider shows the f32 default (0.6000000238), which must not count as an edit.
    let bare = "scale = 0.6\n[layout]\nwidget = \"keyboard\"\n".to_owned();
    let files = [
        (
            "default",
            std::fs::read_to_string("assets/profiles/default.toml").unwrap(),
        ),
        (
            "gamepad",
            std::fs::read_to_string("assets/profiles/gamepad.toml").unwrap(),
        ),
        ("bare", bare),
    ];
    for (name, text) in files {
        let mut state = AppUi::new();
        state.page = Page::Profiles;
        let host = host(&[name]);
        let seen = frames(&mut state, &host, &text, 4);
        assert!(state.profile.is_some(), "{name} loaded");
        assert!(
            !state.dirty(),
            "{name}: opening marked it changed: {}",
            serde_json::to_string(state.profile.as_ref().unwrap()).unwrap()
        );
        assert!(
            !seen.iter().any(|c| matches!(c, Command::Preview(_))),
            "{name}: no preview without edits"
        );
    }
}

#[test]
fn every_page_draws() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    for page in [
        Page::Home,
        Page::Profiles,
        Page::Styles,
        Page::Cursor,
        Page::Settings,
        Page::About,
    ] {
        let mut state = AppUi::new();
        state.page = page;
        frames(&mut state, &host(&["default"]), &text, 2);
        assert!(state.profile.is_some());
    }
}

#[test]
fn top_bar_tabs_and_cards_switch_pages() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host(&["default"]);
    let ctx = context();
    let mut state = AppUi::new();
    frame(&ctx, &mut state, &host, &text, Vec::new());
    let mut pages = Vec::new();
    for x in (0..400).step_by(8) {
        click(&ctx, &mut state, &host, &text, egui::pos2(x as f32, 26.0));
        if pages.last() != Some(&state.page) {
            pages.push(state.page);
        }
    }
    assert!(
        pages.contains(&Page::Home) && pages.contains(&Page::Styles),
        "{}",
        pages.len()
    );

    state.page = Page::Home;
    frame(&ctx, &mut state, &host, &text, Vec::new());
    for y in (60..700).step_by(8) {
        click(&ctx, &mut state, &host, &text, egui::pos2(120.0, y as f32));
        if state.page == Page::Profiles {
            break;
        }
    }
    assert!(
        state.page == Page::Profiles,
        "a profile card opens the editor"
    );
}

#[test]
fn a_style_card_restyles_the_working_copy() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host(&["default"]);
    let ctx = context();
    let mut state = AppUi::new();
    state.page = Page::Styles;
    let seen = frames(&mut state, &host, &text, 2);
    let renders = seen
        .iter()
        .filter(|c| matches!(c, Command::Render { .. }))
        .count();
    use crate::profile::style::{GamepadStyle, KeyboardStyle, MouseStyle, Preset};
    assert_eq!(
        renders,
        KeyboardStyle::ALL.len() + MouseStyle::ALL.len() + GamepadStyle::ALL.len(),
        "a card per style"
    );

    let style = |state: &AppUi, i: usize| {
        let layout = &state.profile.as_ref().unwrap()["layout"]["column"][1]["row"][i];
        layout.get("style").cloned()
    };
    for y in (60..900).step_by(20) {
        click(&ctx, &mut state, &host, &text, egui::pos2(700.0, y as f32));
        if style(&state, 0).is_some() || style(&state, 1).is_some() {
            break;
        }
    }
    assert!(state.dirty(), "a card was clicked");
    assert!(
        style(&state, 0).is_some() != style(&state, 1).is_some(),
        "one widget restyled"
    );
}

#[test]
fn home_tiles_ask_for_each_display() {
    use crate::settings::Display;
    // Screen is on already, so its tile asks for nothing; the others sit further right.
    let window = commands_down_column(Page::Home, 464.0);
    assert!(
        window
            .iter()
            .any(|c| matches!(c, Command::SetDisplay(Display::Obs))),
        "{window:?}"
    );
    let hidden = commands_down_column(Page::Home, 754.0);
    assert!(
        hidden
            .iter()
            .any(|c| matches!(c, Command::SetDisplay(Display::Hidden))),
        "{hidden:?}"
    );
    assert!(
        !window
            .iter()
            .chain(&hidden)
            .any(|c| matches!(c, Command::SetDisplay(Display::Screen)))
    );
}

#[test]
fn settings_switches_ask_for_their_setting() {
    let seen = commands_down_column(Page::Settings, 856.0);
    for (name, found) in [
        (
            "hide from recordings",
            seen.iter()
                .any(|c| matches!(c, Command::SetHideFromCapture(true))),
        ),
        (
            "show window at start",
            seen.iter()
                .any(|c| matches!(c, Command::SetShowWindowAtStart(true))),
        ),
        (
            "start with windows",
            seen.iter()
                .any(|c| matches!(c, Command::SetStartWithWindows(true))),
        ),
    ] {
        assert!(found, "{name}: {seen:?}");
    }
}

#[test]
fn closing_a_dirty_profile_ends_its_preview_without_waiting_for_status() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    // The overlay hasn't reported the preview yet: `previewing` is still false.
    let host = host(&["default"]);
    let mut state = AppUi::new();
    frames(&mut state, &host, &text, 2);
    state.previewed = Some(serde_json::json!({ "gap": 2 }));
    let seen = frames(&mut state, &host, &text, 1);
    assert!(seen.iter().any(|c| matches!(c, Command::EndPreview)));
}

#[test]
fn about_can_open_the_logs_folder() {
    let seen = commands_down_column(Page::About, 400.0);
    assert!(
        seen.iter().any(|c| matches!(c, Command::OpenLogsFolder)),
        "{seen:?}"
    );
}

#[test]
fn quit_closes_at_once_without_changes() {
    let mut state = AppUi::new();
    state.request_quit();
    assert!(state.quitting());
    assert!(state.take_close());
}

#[test]
fn quit_with_changes_asks_and_can_be_cancelled() {
    let mut state = AppUi::new();
    state.saved = serde_json::json!({ "gap": 1 });
    state.profile = Some(serde_json::json!({ "gap": 2 }));
    state.request_quit();
    assert!(!state.take_close(), "asks first");
    assert!(matches!(state.confirm, Some(Confirm::Close)));
    state.on_result(
        Command::Save {
            name: "x".into(),
            profile: serde_json::json!({}),
        },
        Err("disk full".into()),
        None,
    );
    assert!(
        state.quitting(),
        "only a save started by the prompt cancels"
    );
}

#[test]
fn styles_and_cursor_edit_the_profile_on_the_overlay() {
    let mut host = host(&["default", "Pusto"]);
    let ctx = context();
    for page in [Page::Styles, Page::Cursor] {
        host.active = Some("default".into());
        let mut state = AppUi::new();
        let text = "[layout]\nwidget = \"keyboard\"\n";
        frame(&ctx, &mut state, &host, text, Vec::new());
        state.page = page;
        host.active = Some("Pusto".into());
        frame(&ctx, &mut state, &host, text, Vec::new());
        assert_eq!(state.selected.as_deref(), Some("Pusto"));
    }
}

/// Every text a page shows, with where it ends; `clipped` ones ran out of room and got "…".
struct Shown {
    text: String,
    right: f32,
    clipped: bool,
}

fn texts(shape: &egui::Shape, out: &mut Vec<Shown>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
        egui::Shape::Text(t) => out.push(Shown {
            text: t.galley.text().to_owned(),
            right: t.pos.x + t.galley.rect.right(),
            clipped: t.galley.elided,
        }),
        _ => {}
    }
}

/// Pages and editor states that show most of the texts.
fn tour(language: &str, width: f32, mut check: impl FnMut(&str, Vec<Shown>)) {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let all = r#"[layout]
        [[layout.row]]
        widget = "keyboard"
        [[layout.row]]
        widget = "mouse"
        [[layout.row]]
        widget = "gamepad"
        width = 300"#;
    type Setup = fn(&mut AppUi, &HostView);
    let states: [(&str, Page, &str, Setup); 17] = [
        ("home", Page::Home, &text, |_, _| {}),
        ("obs", Page::Home, &text, |s, h| s.open_obs_setup(h)),
        ("name", Page::Profiles, &text, |s, _| {
            s.start_naming(NamingMode::New)
        }),
        ("widgets", Page::Profiles, &text, |_, _| {}),
        ("widget keyboard", Page::Profiles, all, |s, _| {
            s.arrange.selected = Some(0)
        }),
        ("widget gamepad", Page::Profiles, all, |s, _| {
            s.arrange.selected = Some(2)
        }),
        ("pro mouse", Page::Profiles, &text, |s, _| {
            s.arrange.open_pro_mouse(2)
        }),
        ("pro key", Page::Profiles, &text, |s, _| {
            s.arrange.open_pro("KeyW")
        }),
        ("placement", Page::Profiles, &text, |s, _| s.tab = 1),
        ("games", Page::Profiles, &text, |s, _| s.tab = 2),
        ("styles", Page::Styles, &text, |_, _| {}),
        ("styles mouse", Page::Styles, &text, |s, _| {
            s.styles.set_tab(1)
        }),
        ("styles gamepad", Page::Styles, all, |s, _| {
            s.styles.set_tab(2)
        }),
        ("quit", Page::Styles, &text, |s, _| {
            s.profile.as_mut().unwrap()["scale"] = serde_json::json!(0.7);
            s.request_quit();
        }),
        ("cursor", Page::Cursor, &text, |_, _| {}),
        ("settings", Page::Settings, &text, |_, _| {}),
        ("about", Page::About, &text, |_, _| {}),
    ];
    for (name, page, file, setup) in states {
        let ctx = context();
        let mut host = host(&["p1", "p2"]);
        host.language = language.into();
        let mut state = AppUi::new();
        state.page = page;
        let mut shown = Vec::new();
        for i in 0..8 {
            if i == 4 {
                setup(&mut state, &host);
            }
            // Tall, so nothing is scrolled out of the check.
            let mut output = run(&ctx, &mut state, &host, Vec::new(), (width, 6000.0));
            output.textures_delta.clear();
            state.take_commands_answered(file, &host);
            shown.clear();
            for shape in &output.shapes {
                texts(&shape.shape, &mut shown);
            }
        }
        assert!(shown.len() > 5, "{name} drew nothing");
        check(name, shown);
    }
}

#[test]
fn texts_fit_the_window_in_every_language() {
    let mut bad = Vec::new();
    for (language, _) in crate::lang::ALL {
        for width in [960.0, 1280.0] {
            tour(language, width, |page, shown| {
                for t in shown {
                    if t.right > width + 0.5 || t.clipped {
                        bad.push(format!(
                            "{language} {width} {page}: {:?} ends at {}",
                            t.text, t.right
                        ));
                    }
                }
            });
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn every_text_is_translated() {
    // Names, units, key labels and file formats stay as they are.
    const KEPT: &[&str] = &[
        "Inlay",
        "OBS",
        "Ctrl",
        "Alt",
        "Shift",
        "Esc",
        "Windows",
        "WebSocket",
        "CSS",
        "SVG",
        "Pro",
        "DPI",
        "HUD",
        "Xbox",
        "DualSense",
        "PS",
        "RGB",
        "px",
        "exe",
        "game",
        "DISPLAY",
        "English",
        "Español",
        "UI",
        "Segoe",
        "Calibri",
        "Symbol",
        "Arial",
        "Bahnschrift",
        "Consolas",
        "Georgia",
        "Tahoma",
        "Trebuchet",
        "Verdana",
        "F",
        "Xinput",
        "GitHub",
        "Dualsense",
        "Vaelit",
        "NekoPoint",
        "MIT",
        "KeyW",
        "p",
        "x",
        "id",
        "test",
        "D",
        "A",
        "B",
        "X",
        "Y",
    ];
    let mut bad = std::collections::BTreeSet::new();
    tour("ru", 1280.0, |page, shown| {
        for t in shown {
            let words = t
                .text
                .split(|c: char| !c.is_ascii_alphabetic())
                .filter(|w| !w.is_empty() && !KEPT.contains(w));
            if words.count() > 0 {
                bad.insert(format!("{page}: {:?}", t.text));
            }
        }
    });
    let bad: Vec<_> = bad.into_iter().collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
