//! Headless screenshots of the app window: egui frames rasterized in software to PNG, no window.
//! `cargo test shots -- --ignored`; files land in `target/shots/`;
//! `SHOTS_LANG=ru` shows another language.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ImageData, Primitive, TextureId, Vertex};

use super::tests::{context, host, run};
use super::*;

const PPP: f32 = 1.25;

struct Texture {
    size: [usize; 2],
    pixels: Vec<egui::Color32>,
}

#[derive(Default)]
pub struct Raster {
    textures: HashMap<TextureId, Texture>,
}

impl Raster {
    pub fn apply(&mut self, delta: &egui::TexturesDelta) {
        for (id, d) in delta
            .set
            .iter()
            .flat_map(|(id, ds)| ds.iter().map(move |d| (id, d)))
        {
            let ImageData::Color(image) = &d.image;
            let [w, h] = image.size;
            match d.pos {
                None => {
                    self.textures.insert(
                        *id,
                        Texture {
                            size: [w, h],
                            pixels: image.pixels.clone(),
                        },
                    );
                }
                Some([x0, y0]) => {
                    let t = self.textures.get_mut(id).expect("patch of a known texture");
                    for y in 0..h {
                        for x in 0..w {
                            t.pixels[(y0 + y) * t.size[0] + x0 + x] = image.pixels[y * w + x];
                        }
                    }
                }
            }
        }
    }

    pub fn paint(&self, prims: &[ClippedPrimitive], size: [usize; 2]) -> Vec<[f32; 4]> {
        let mut out = vec![[0.0; 4]; size[0] * size[1]];
        for prim in prims {
            let Primitive::Mesh(mesh) = &prim.primitive else {
                continue;
            };
            let Some(tex) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let c = prim.clip_rect;
            let clip = [
                (c.min.x * PPP).max(0.0) as i32,
                (c.min.y * PPP).max(0.0) as i32,
                ((c.max.x * PPP).ceil() as i32).min(size[0] as i32),
                ((c.max.y * PPP).ceil() as i32).min(size[1] as i32),
            ];
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|k| &mesh.vertices[tri[k] as usize]);
                triangle(&mut out, size, clip, v, tex);
            }
        }
        out
    }
}

fn triangle(
    out: &mut [[f32; 4]],
    size: [usize; 2],
    clip: [i32; 4],
    v: [&Vertex; 3],
    tex: &Texture,
) {
    let p = v.map(|v| (v.pos.x * PPP, v.pos.y * PPP));
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if area.abs() < 1e-6 {
        return;
    }
    let x0 = (p.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32).max(clip[0]);
    let x1 = (p.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32).min(clip[2]);
    let y0 = (p.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32).max(clip[1]);
    let y1 = (p.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32).min(clip[3]);
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((p[1].0 - px) * (p[2].1 - py) - (p[2].0 - px) * (p[1].1 - py)) / area;
            let w1 = ((p[2].0 - px) * (p[0].1 - py) - (p[0].0 - px) * (p[2].1 - py)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let w = [w0, w1, w2];
            let lerp =
                |f: &dyn Fn(&Vertex) -> f32| w[0] * f(v[0]) + w[1] * f(v[1]) + w[2] * f(v[2]);
            let (u, vv) = (lerp(&|v| v.uv.x), lerp(&|v| v.uv.y));
            let tx = ((u * tex.size[0] as f32) as usize).min(tex.size[0] - 1);
            let ty = ((vv * tex.size[1] as f32) as usize).min(tex.size[1] - 1);
            let t = tex.pixels[ty * tex.size[0] + tx];
            let src: [f32; 4] =
                std::array::from_fn(|i| lerp(&|v| v.color[i] as f32 / 255.0) * t[i] as f32 / 255.0);
            let dst = &mut out[y as usize * size[0] + x as usize];
            for i in 0..4 {
                dst[i] = src[i] + dst[i] * (1.0 - src[3]);
            }
        }
    }
}

pub fn save(pixels: &[[f32; 4]], size: [usize; 2], path: &std::path::Path) {
    let mut pixmap = tiny_skia::Pixmap::new(size[0] as u32, size[1] as u32).unwrap();
    for (dst, src) in pixmap.pixels_mut().iter_mut().zip(pixels) {
        let c = src.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        *dst = tiny_skia::PremultipliedColorU8::from_rgba(c[0], c[1], c[2], 255).unwrap();
    }
    pixmap.save_png(path).unwrap();
}

/// Renders `page` at a logical window size after `frames` frames.
pub fn shoot(page: Page, size: (f32, f32), name: &str) {
    shoot_with(page, size, name, |_| {});
}

pub fn shoot_with(page: Page, size: (f32, f32), name: &str, setup: impl FnOnce(&mut AppUi)) {
    render(page, size, name, host(&["default", "gamepad"]), setup);
}

fn shoot_host(page: Page, size: (f32, f32), name: &str, host: HostView) {
    render(page, size, name, host, |_| {});
}

fn render(
    page: Page,
    size: (f32, f32),
    name: &str,
    mut host: HostView,
    setup: impl FnOnce(&mut AppUi),
) {
    if let Ok(language) = std::env::var("SHOTS_LANG") {
        host.language = language;
    }
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let ctx = context();
    ctx.set_pixels_per_point(PPP);
    let mut state = AppUi::new();
    state.page = page;
    let mut setup = Some(setup);
    let mut raster = Raster::default();
    let px = [(size.0 * PPP) as usize, (size.1 * PPP) as usize];
    let mut last = None;
    for frame in 0..8 {
        // After the profile has loaded, which resets editor state.
        if frame == 3 {
            (setup.take().unwrap())(&mut state);
        }
        let mut output = run(&ctx, &mut state, &host, Vec::new(), size);
        state.take_commands_answered(&text, &host);
        raster.apply(&output.textures_delta);
        output.textures_delta.clear();
        last = Some(ctx.tessellate(output.shapes, output.pixels_per_point));
    }
    let dir = std::path::Path::new("target/shots");
    std::fs::create_dir_all(dir).unwrap();
    save(
        &raster.paint(&last.unwrap(), px),
        px,
        &dir.join(format!("{name}.png")),
    );
}

#[test]
#[ignore]
fn shots() {
    let pages = [
        (Page::Home, "home"),
        (Page::Profiles, "profiles"),
        (Page::Styles, "styles"),
        (Page::Settings, "settings"),
        (Page::About, "about"),
    ];
    for (page, name) in pages {
        for (w, h) in [(1280.0, 820.0), (900.0, 640.0)] {
            shoot(page, (w, h), &format!("{name}-{w}x{h}"));
        }
    }
    // Whole pages, for what sits below the fold.
    shoot_with(
        Page::Profiles,
        (1280.0, 1100.0),
        "profiles-placement",
        |s| s.tab = 1,
    );
    shoot(Page::Styles, (1280.0, 1500.0), "styles-full");
    shoot_with(Page::Profiles, (1280.0, 700.0), "profiles-games", |s| {
        s.tab = 2;
        s.games.games = [("cs2.exe".to_owned(), "default".to_owned())].into();
    });
    shoot_with(Page::Settings, (1280.0, 900.0), "settings-update", |s| {
        s.update = Some(Ok(Some("9.0.0".to_owned())));
    });
    shoot_with(Page::Styles, (1280.0, 900.0), "studio", |s| {
        let mut studio = super::studio::Studio::scratch("keyboard");
        studio.name = "My arrow".into();
        studio.node.insert(
            "points".into(),
            serde_json::json!([[50, 0], [100, 35], [85, 100], [15, 100], [0, 35]]),
        );
        studio
            .node
            .insert("key_color_2".into(), serde_json::json!([90, 40, 120]));
        s.styles.studio = Some(studio);
    });
    shoot_with(Page::Styles, (1280.0, 900.0), "studio-mouse", |s| {
        s.styles.studio = Some(super::studio::Studio::scratch("mouse"));
    });
    shoot_with(Page::Styles, (1280.0, 2200.0), "styles-mine-chosen", |s| {
        let file = serde_json::json!({ "widget": "keyboard", "style": "hive",
            "outline_color": [120, 200, 255] });
        let keyboard = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][0];
        keyboard["style"] = "hive".into();
        keyboard["outline_color"] = serde_json::json!([120, 200, 255]);
        s.styles
            .on_files(vec![("Blue hive".into(), Ok(file))], &mut s.commands);
    });
    shoot_with(Page::Profiles, (1280.0, 1000.0), "pro-key", |s| {
        let keyboard = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][0];
        keyboard["style"] = "tangerine".into();
        keyboard["preset"] = "compact".into();
        s.arrange.open_pro("KeyW");
    });
    shoot_with(Page::Profiles, (1280.0, 1000.0), "pro-mouse", |s| {
        let mouse = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][1];
        mouse["style"] = "ultralight".into();
        s.arrange.open_pro_mouse(2);
    });
    shoot_with(Page::Styles, (1280.0, 2400.0), "styles-tangerine", |s| {
        let keyboard = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][0];
        keyboard["style"] = "tangerine".into();
    });
    shoot_with(Page::Styles, (1600.0, 1000.0), "styles-pro", |s| {
        let keyboard = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][0];
        keyboard["style"] = "tangerine".into();
        keyboard["preset"] = "compact".into();
        s.styles.pro = true;
        s.styles.picked = vec!["KeyW".into()];
    });
    shoot_with(Page::Styles, (1600.0, 1000.0), "styles-pro-mouse", |s| {
        let mouse = &mut s.profile.as_mut().unwrap()["layout"]["column"][1]["row"][1];
        mouse["style"] = "ultralight".into();
        s.styles.pro = true;
        s.styles.set_tab(1);
    });
    shoot_with(Page::Styles, (1280.0, 900.0), "styles-gamepad", |s| {
        let layout = &mut s.profile.as_mut().unwrap()["layout"];
        *layout = serde_json::json!({ "row": [{ "widget": "gamepad", "style": "carbon" }] });
        s.styles.set_tab(2);
    });
    shoot_host(
        Page::Home,
        (960.0, 900.0),
        "home-rows",
        host(&["default", "gamepad", "Pusto", "stream"]),
    );
    shoot_with(Page::Styles, (1280.0, 700.0), "quit", |s| {
        s.profile.as_mut().unwrap()["scale"] = serde_json::json!(0.7);
        s.request_quit();
    });
    shoot_with(Page::Profiles, (1280.0, 1000.0), "widget-size", |s| {
        s.arrange.open_pro_mouse(2);
    });
    let mut two = host(&["default", "gamepad"]);
    two.monitors = vec![two.monitors[0].clone(), two.monitors[0].clone()];
    two.monitors[1].index = 1;
    two.monitors[1].primary = false;
    two.screens = [("1".to_owned(), "gamepad".to_owned())].into();
    let mut fx = host(&["default", "gamepad"]);
    fx.cursor = crate::cursor_style::CursorEffects::presets()[1].1;
    fx.cursor_presets = [
        ("Стрим".to_owned(), fx.cursor),
        ("Work".to_owned(), Default::default()),
    ]
    .into();
    shoot_host(Page::Cursor, (1280.0, 1500.0), "cursor", fx);
    let both = || {
        let mut two = host(&["default", "gamepad"]);
        two.monitors = vec![two.monitors[0].clone(), two.monitors[0].clone()];
        two.monitors[1].index = 1;
        two.monitors[1].primary = false;
        two
    };
    shoot_host(Page::Settings, (1280.0, 1100.0), "settings-screens", two);
    render(
        Page::Profiles,
        (1280.0, 1100.0),
        "screens-widgets",
        both(),
        |s| {
            s.arrange.open_pro_mouse(2);
        },
    );
    render(
        Page::Profiles,
        (1280.0, 1000.0),
        "screens-many",
        both(),
        |s| {
            s.arrange.selected = Some(1);
            s.arrange.also = vec![2];
        },
    );
    shoot_with(Page::Styles, (1280.0, 2200.0), "styles-mine", |s| {
        let file = serde_json::json!({ "widget": "keyboard", "style": "hive",
            "outline_color": [120, 200, 255] });
        let broken = Err("expected a value at line 2".to_owned());
        s.styles.on_files(
            vec![("Blue hive".into(), Ok(file)), ("Broken".into(), broken)],
            &mut s.commands,
        );
    });
    let mut obs = host(&["default", "gamepad"]);
    obs.monitors = vec![obs.monitors[0].clone(), obs.monitors[0].clone()];
    obs.monitors[1].primary = false;
    render(Page::Home, (1280.0, 900.0), "obs-setup", obs, |s| {
        let mut two = host(&["default"]);
        two.main_monitor = 0;
        s.open_obs_setup(&two);
        s.obs.as_mut().unwrap().game_only();
    });
    render(
        Page::Home,
        (1280.0, 900.0),
        "obs-row",
        host(&["default"]),
        |s| {
            s.page = Page::Home;
        },
    );
    shoot_with(Page::Styles, (1280.0, 1000.0), "styles-mouse", |s| {
        s.styles.set_tab(1)
    });
    // The default profile's keyboard, selected on the canvas.
    shoot_with(Page::Profiles, (1280.0, 1000.0), "profiles-keyboard", |s| {
        s.arrange.selected = Some(1);
    });
}
