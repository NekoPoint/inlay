//! "Set up OBS": builds Inlay's scenes in a running OBS over its WebSocket server (protocol 5).
//! Only scenes and sources named `Inlay …` are touched.

use crate::lang::t;
use crate::tr;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tungstenite::{Message, WebSocket};

/// What to do in OBS to let Inlay in; shown before and after a failed try.
pub const ENABLE_HINT: &str =
    "In OBS: Tools → WebSocket Server Settings → tick \"Enable WebSocket server\" → OK.";

/// The answers of the setup dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Answers {
    /// Record the whole screen; otherwise only the game.
    pub whole_screen: bool,
    /// Monitor indexes to make a scene for.
    pub screens: Vec<usize>,
    /// Show them on the player's own screen too. A screen capture then already has them.
    pub on_screen: bool,
    /// What to add as sources of their own: keyboard and mouse, cursor effects.
    pub overlay: bool,
    pub cursor: bool,
    pub switch: bool,
}

/// One monitor to set up, in physical desktop px.
#[derive(Debug)]
pub struct Screen {
    pub index: usize,
    /// left, top, right, bottom.
    pub bounds: [i32; 4],
}

/// Port and password, read from OBS's own settings so nothing has to be typed.
pub fn server_config() -> Result<(u16, String)> {
    let path = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .context("no APPDATA")?
        .join("obs-studio/plugin_config/obs-websocket/config.json");
    let text = std::fs::read_to_string(path)
        .context(t("OBS settings not found: start OBS once, then try again"))?;
    let config: Value = serde_json::from_str(&text).context("OBS WebSocket settings")?;
    if config["server_enabled"] != true {
        bail!(tr!(
            "The WebSocket server of OBS is off. {} Then press the button again.",
            t(ENABLE_HINT)
        ));
    }
    let port = config["server_port"].as_u64().unwrap_or(4455) as u16;
    let password = config["server_password"].as_str().unwrap_or_default();
    Ok((port, password.to_owned()))
}

fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |text: String| {
        base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes()))
    };
    hash(hash(format!("{password}{salt}")) + challenge)
}

struct Obs {
    socket: WebSocket<TcpStream>,
    sent: u32,
}

impl Obs {
    fn connect(port: u16, password: &str) -> Result<Self> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
            .with_context(|| tr!("OBS doesn't answer: is it running? {}", t(ENABLE_HINT)))?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{port}"), stream)
            .map_err(|e| anyhow!("connect to OBS: {e}"))?;
        let mut obs = Self { socket, sent: 0 };
        let hello = obs.receive()?;
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
        let auth = &hello["d"]["authentication"];
        if let (Some(salt), Some(challenge)) = (auth["salt"].as_str(), auth["challenge"].as_str()) {
            identify["authentication"] = authentication(password, salt, challenge).into();
        }
        obs.send(json!({ "op": 1, "d": identify }))?;
        anyhow::ensure!(
            obs.receive()?["op"] == 2,
            "{}",
            t("OBS refused the password")
        );
        Ok(obs)
    }

    fn send(&mut self, message: Value) -> Result<()> {
        self.socket
            .send(Message::text(message.to_string()))
            .context("send to OBS")
    }

    fn receive(&mut self) -> Result<Value> {
        loop {
            match self.socket.read().context("read from OBS")? {
                Message::Text(text) => return serde_json::from_str(&text).context("OBS answer"),
                Message::Close(_) => {
                    bail!(t("OBS closed the connection (wrong password?)").to_owned())
                }
                _ => {}
            }
        }
    }

    /// The response data, or why OBS refused.
    fn call(&mut self, kind: &str, data: Value) -> Result<Value> {
        self.sent += 1;
        let id = self.sent.to_string();
        self.send(
            json!({ "op": 6, "d": { "requestType": kind, "requestId": id, "requestData": data } }),
        )?;
        loop {
            let mut answer = self.receive()?;
            if answer["op"] != 7 || answer["d"]["requestId"] != id.as_str() {
                continue;
            }
            let status = &answer["d"]["requestStatus"];
            if status["result"] != true {
                bail!(
                    "OBS {kind}: {}",
                    status["comment"].as_str().unwrap_or("refused")
                );
            }
            return Ok(answer["d"]["responseData"].take());
        }
    }

    fn names(&mut self, request: &str, list: &str, key: &str) -> Result<Vec<String>> {
        let answer = self.call(request, json!({}))?;
        Ok(answer[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v[key].as_str().map(str::to_owned))
            .collect())
    }

    /// The source `name` with these settings in `scene`; returns its item id there.
    fn source(&mut self, scene: &str, name: &str, kind: &str, settings: Value) -> Result<i64> {
        let exists = self
            .names("GetInputList", "inputs", "inputName")?
            .iter()
            .any(|n| n == name);
        let answer = if !exists {
            self.call(
                "CreateInput",
                json!({ "sceneName": scene, "inputName": name, "inputKind": kind, "inputSettings": settings }),
            )?
        } else {
            self.call(
                "SetInputSettings",
                json!({ "inputName": name, "inputSettings": settings }),
            )?;
            let at = json!({ "sceneName": scene, "sourceName": name });
            match self.call("GetSceneItemId", at.clone()) {
                Ok(answer) => answer,
                Err(_) => self.call("CreateSceneItem", at)?,
            }
        };
        answer["sceneItemId"]
            .as_i64()
            .context("OBS gave no item id")
    }

    fn remove(&mut self, scene: &str, name: &str) -> Result<()> {
        if let Ok(answer) = self.call(
            "GetSceneItemId",
            json!({ "sceneName": scene, "sourceName": name }),
        ) {
            self.call(
                "RemoveSceneItem",
                json!({ "sceneName": scene, "sceneItemId": answer["sceneItemId"] }),
            )?;
        }
        Ok(())
    }

    /// Fits the item into `rect` (x, y, width, height on the OBS canvas).
    fn place(&mut self, scene: &str, item: i64, [x, y, w, h]: [f64; 4]) -> Result<()> {
        let transform = json!({
            "positionX": x, "positionY": y, "alignment": 5,
            "boundsType": "OBS_BOUNDS_SCALE_INNER", "boundsAlignment": 0,
            "boundsWidth": w.max(1.0), "boundsHeight": h.max(1.0),
        });
        self.call(
            "SetSceneItemTransform",
            json!({ "sceneName": scene, "sceneItemId": item, "sceneItemTransform": transform }),
        )?;
        Ok(())
    }

    /// OBS's id of the monitor at `left`, `top`.
    fn monitor_id(&mut self, input: &str, left: i32, top: i32) -> Result<Value> {
        let answer = self.call(
            "GetInputPropertiesListPropertyItems",
            json!({ "inputName": input, "propertyName": "monitor_id" }),
        )?;
        let at = format!("@ {left},{top}");
        answer["propertyItems"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|item| {
                let name = item["itemName"].as_str().unwrap_or_default();
                // "… @ 0,0" must not take "@ 0,00…": the position ends the name or a " (" follows.
                name.split_once(&at)
                    .is_some_and(|(_, rest)| rest.is_empty() || rest.starts_with(' '))
            })
            .map(|item| item["itemValue"].clone())
            .context(t(
                "OBS doesn't list this monitor; choose it by hand in the source's properties",
            ))
    }
}

/// Makes a scene per screen; returns their names. `url` is the Browser Source address.
pub fn setup(
    port: u16,
    password: &str,
    url: &str,
    answers: &Answers,
    screens: &[Screen],
) -> Result<Vec<String>> {
    let mut obs = Obs::connect(port, password)?;
    let video = obs.call("GetVideoSettings", json!({}))?;
    let canvas = |key: &str| video[key].as_f64().context("OBS video settings");
    let (cw, ch) = (canvas("baseWidth")?, canvas("baseHeight")?);
    let existing = obs.names("GetSceneList", "scenes", "sceneName")?;
    let mut made = Vec::new();
    let layers = !(answers.whole_screen && answers.on_screen);
    for screen in screens {
        let n = screen.index + 1;
        let scene = format!("Inlay - Screen {n}");
        if !existing.contains(&scene) {
            obs.call("CreateScene", json!({ "sceneName": scene }))?;
        }
        let [left, top, right, bottom] = screen.bounds;
        let (mw, mh) = (f64::from(right - left), f64::from(bottom - top));
        // The monitor, fitted into the canvas.
        let k = (cw / mw).min(ch / mh);
        let (ox, oy) = ((cw - mw * k) / 2.0, (ch - mh * k) / 2.0);
        let whole = [ox, oy, mw * k, mh * k];

        let display = format!("Inlay display {n}");
        let game = format!("Inlay game {n}");
        let overlay = format!("Inlay keyboard {n}");
        let cursor = format!("Inlay cursor {n}");
        let capture = if answers.whole_screen {
            obs.remove(&scene, &game)?;
            let item = obs.source(&scene, &display, "monitor_capture", json!({}))?;
            let id = obs.monitor_id(&display, left, top)?;
            obs.call(
                "SetInputSettings",
                json!({ "inputName": display, "inputSettings": { "monitor_id": id } }),
            )?;
            item
        } else {
            obs.remove(&scene, &display)?;
            let settings = json!({ "capture_mode": "any_fullscreen" });
            obs.source(&scene, &game, "game_capture", settings)?
        };
        obs.place(&scene, capture, whole)?;
        obs.call(
            "SetSceneItemIndex",
            json!({ "sceneName": scene, "sceneItemId": capture, "sceneItemIndex": 0 }),
        )?;

        let size = (right - left, bottom - top);
        let browsers = [
            (
                layers && answers.overlay,
                overlay,
                // The page places the overlay itself, so another profile lands right too.
                format!("{url}?full"),
            ),
            (
                layers && answers.cursor,
                cursor,
                format!("{url}cursor?screen={n}"),
            ),
        ];
        // Sources left from an earlier setup would double what the capture already has.
        for (wanted, name, url) in browsers {
            if !wanted {
                obs.remove(&scene, &name)?;
                continue;
            }
            let settings = json!({ "url": url, "width": size.0, "height": size.1 });
            let item = obs.source(&scene, &name, "browser_source", settings)?;
            obs.place(&scene, item, whole)?;
            // Picks up a newer page; a source just made may not offer the button yet.
            let _ = obs.call(
                "PressInputPropertiesButton",
                json!({ "inputName": name, "propertyName": "refreshnocache" }),
            );
        }
        made.push(scene);
    }
    // Never change what goes out live.
    if answers.switch
        && let Some(first) = made.first()
        && obs.call("GetStreamStatus", json!({}))?["outputActive"] != true
        && obs.call("GetRecordStatus", json!({}))?["outputActive"] != true
    {
        obs.call("SetCurrentProgramScene", json!({ "sceneName": first }))?;
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// An OBS that accepts everything; returns the requests it got.
    fn fake_obs() -> (u16, std::thread::JoinHandle<Vec<(String, Value)>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let serve = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
            let send = |ws: &mut WebSocket<TcpStream>, v: Value| {
                ws.send(Message::text(v.to_string())).unwrap();
            };
            send(
                &mut ws,
                json!({ "op": 0, "d": { "authentication": { "salt": "s", "challenge": "c" } } }),
            );
            let identify: Value =
                serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(
                identify["d"]["authentication"],
                authentication("pw", "s", "c")
            );
            send(&mut ws, json!({ "op": 2, "d": {} }));
            let mut seen = Vec::new();
            while let Ok(Message::Text(text)) = ws.read() {
                let request: Value = serde_json::from_str(&text).unwrap();
                let d = &request["d"];
                let kind = d["requestType"].as_str().unwrap().to_owned();
                let data = match kind.as_str() {
                    "GetVideoSettings" => json!({ "baseWidth": 1920, "baseHeight": 1080 }),
                    "CreateInput" => json!({ "sceneItemId": 7 }),
                    "GetInputPropertiesListPropertyItems" => json!({ "propertyItems": [
                        { "itemName": "B: 1920x1080 @ 2560,0", "itemValue": "b" },
                        { "itemName": "A: 2560x1440 @ 0,0 (Primary Monitor)", "itemValue": "a" },
                    ] }),
                    _ => json!({}),
                };
                let found = kind != "GetSceneItemId";
                seen.push((kind, d["requestData"].clone()));
                send(
                    &mut ws,
                    json!({ "op": 7, "d": {
                    "requestId": d["requestId"], "requestStatus": { "result": found }, "responseData": data,
                } }),
                );
            }
            seen
        });
        (port, serve)
    }

    fn run(whole_screen: bool, on_screen: bool) -> Vec<(String, Value)> {
        let (port, serve) = fake_obs();
        let answers = Answers {
            whole_screen,
            on_screen,
            screens: vec![0],
            overlay: true,
            cursor: true,
            switch: true,
        };
        let screen = Screen {
            index: 0,
            bounds: [0, 0, 2560, 1440],
        };
        let made = setup(port, "pw", "http://x/", &answers, &[screen]).unwrap();
        assert_eq!(made, ["Inlay - Screen 1"]);
        serve.join().unwrap()
    }

    fn created(seen: &[(String, Value)]) -> Vec<&str> {
        seen.iter()
            .filter(|(k, _)| k == "CreateInput")
            .map(|(_, d)| d["inputKind"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn a_game_gets_the_overlay_and_cursor_on_top() {
        let seen = run(false, true);
        assert_eq!(
            created(&seen),
            ["game_capture", "browser_source", "browser_source"]
        );
        // Every layer covers the capture: 2560×1440 fills a 1920×1080 canvas.
        assert!(
            seen.iter()
                .filter(|(k, _)| k == "SetSceneItemTransform")
                .all(|(_, d)| d["sceneItemTransform"]["boundsWidth"] == 1920.0)
        );
        assert!(
            seen.iter().any(|(k, d)| {
                k == "CreateInput" && d["inputSettings"]["url"] == "http://x/?full"
            })
        );
    }

    #[test]
    fn a_screen_only_viewers_see_gets_layers_too() {
        assert_eq!(
            created(&run(true, false)),
            ["monitor_capture", "browser_source", "browser_source"]
        );
    }

    #[test]
    fn a_screen_with_the_overlay_on_it_needs_only_its_capture() {
        let seen = run(true, true);
        assert_eq!(created(&seen), ["monitor_capture"]);
        assert!(
            seen.iter().any(|(k, d)| {
                k == "SetInputSettings" && d["inputSettings"]["monitor_id"] == "a"
            })
        );
    }
}
