//! Style files in CSS: `.key` / `.mouse`, their `:active` and `:released` states, mapped one to one
//! onto the style options. A subset, strict on purpose: an unknown line is an error that says where.

use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
enum Kind {
    Color,
    /// A color, or `linear-gradient(top, bottom)`; the second key takes the bottom color.
    Fill(&'static str),
    /// `12px` or `12`.
    Number,
    Word,
    Bold,
    Polygon,
    /// `0 0 8px #color`: the second key takes the blur.
    Shadow(&'static str),
    Drawing,
}
use Kind::{Bold, Color, Drawing, Fill, Number, Polygon, Shadow, Word};

/// Selector, property, style option, value kind.
type Rule = (&'static str, &'static str, &'static str, Kind);

const KEYBOARD: &[Rule] = &[
    (".key", "--shape", "shape", Word),
    (".key", "clip-path", "points", Polygon),
    (".key", "background", "key_color", Fill("key_color_2")),
    (".key", "border-color", "outline_color", Color),
    (".key", "border-width", "border_width", Number),
    (".key", "border-radius", "corner_radius", Number),
    (".key", "color", "label_color", Color),
    (".key", "width", "key_size", Number),
    (".key", "gap", "key_gap", Number),
    (".key", "font-family", "font", Word),
    (".key", "font-size", "font_size", Number),
    (".key", "font-weight", "bold", Bold),
    (".key", "--label-position", "label_position", Word),
    (".key", "--depth", "depth", Number),
    (".key", "--edge-color", "edge_color", Color),
    (".key", "--gloss", "gloss", Number),
    (".key", "--idle-glow", "idle_glow", Number),
    (".key", "--bevel", "bevel", Number),
    (".key", "--plate-color", "plate_color", Color),
    (".key", "--plate-edge-color", "plate_edge_color", Color),
    (
        ".key:active",
        "background",
        "pressed_color",
        Fill("pressed_color_2"),
    ),
    (
        ".key:active",
        "border-color",
        "pressed_outline_color",
        Color,
    ),
    (".key:active", "color", "pressed_label_color", Color),
    (
        ".key:active",
        "box-shadow",
        "glow_color",
        Shadow("glow_size"),
    ),
    (".key:released", "background", "released_color", Color),
];

const MOUSE: &[Rule] = &[
    (".mouse", "--drawing", "svg", Drawing),
    (".mouse", "color", "outline_color", Color),
    (".mouse", "background", "body_color", Color),
    (".mouse", "--accent-color", "accent_color", Color),
    (".mouse", "--scroll-color", "scroll_color", Color),
    (".mouse", "--glow", "glow", Number),
    (".mouse:active", "background", "pressed_color", Color),
    (".mouse:released", "background", "released_color", Color),
];

const NAMED: [(&str, [u8; 4]); 10] = [
    ("transparent", [0, 0, 0, 0]),
    ("white", [255, 255, 255, 255]),
    ("black", [0, 0, 0, 255]),
    ("red", [255, 0, 0, 255]),
    ("green", [0, 128, 0, 255]),
    ("blue", [0, 0, 255, 255]),
    ("yellow", [255, 255, 0, 255]),
    ("orange", [255, 165, 0, 255]),
    ("pink", [255, 192, 203, 255]),
    ("gray", [128, 128, 128, 255]),
];

/// Writes every option of `look` (a full style) as CSS. `drawing` is the SVG file of a custom mouse.
pub fn write(widget: &str, look: &Value, drawing: Option<&str>) -> String {
    let (rules, parts, attribute) = if widget == "mouse" {
        (MOUSE, "buttons", "button")
    } else {
        (KEYBOARD, "keys", "name")
    };
    let mut out = String::from("/* An Inlay style. Edit and save; Inlay rereads it. */\n");
    write_blocks(&mut out, rules, look, None, "", drawing);
    for (name, own) in look[parts].as_object().into_iter().flatten() {
        // Unset options fall back to the whole look, so a shadow or gradient is written complete.
        let mut merged = look.clone();
        for (option, value) in own.as_object().into_iter().flatten() {
            merged[option] = value.clone();
        }
        let label = own.get("label").and_then(Value::as_str);
        let suffix = format!("[{attribute}=\"{name}\"]");
        write_blocks(&mut out, rules, &merged, Some(own), &suffix, None);
        if let Some(label) = label {
            let selector = if widget == "mouse" { ".mouse" } else { ".key" };
            out.push_str(&format!(
                "\n{selector}{suffix} {{\n  content: \"{}\";\n}}\n",
                escape(label)
            ));
        }
    }
    out
}

/// One block per selector state; with `only`, just the options it sets.
fn write_blocks(
    out: &mut String,
    rules: &[Rule],
    look: &Value,
    only: Option<&Value>,
    suffix: &str,
    drawing: Option<&str>,
) {
    let mut blocks: Vec<(&str, String)> = Vec::new();
    for &(selector, property, key, kind) in rules {
        let second = match kind {
            Fill(second) | Shadow(second) => Some(second),
            _ => None,
        };
        let set = |key: &str| only.is_none_or(|o| o.get(key).is_some_and(|v| !v.is_null()));
        if !set(key) && !second.is_some_and(set) {
            continue;
        }
        let value = &look[key];
        let text = match kind {
            Color => color_text(value),
            Fill(second) => match (color_text(value), &look[second]) {
                (Some(top), bottom) if bottom[3].as_u64() != Some(0) => {
                    color_text(bottom).map(|bottom| format!("linear-gradient({top}, {bottom})"))
                }
                (top, _) => top,
            },
            Number => value.as_f64().map(|n| {
                let n = (n * 1000.0).round() / 1000.0;
                match property {
                    "--gloss" | "--idle-glow" | "--glow" => format!("{n}"),
                    _ => format!("{n}px"),
                }
            }),
            Word => value.as_str().map(str::to_owned),
            Bold => value
                .as_bool()
                .map(|b| if b { "bold" } else { "normal" }.to_owned()),
            Polygon => value.as_array().filter(|p| p.len() >= 3).map(|points| {
                let list: Vec<String> = points
                    .iter()
                    .map(|p| format!("{}% {}%", number_text(&p[0]), number_text(&p[1])))
                    .collect();
                format!("polygon({})", list.join(", "))
            }),
            Shadow(blur) => {
                color_text(value).map(|c| format!("0 0 {}px {c}", number_text(&look[blur])))
            }
            Drawing => drawing.map(|file| format!("url(\"{file}\")")),
        };
        let Some(text) = text else { continue };
        let line = format!("  {property}: {text};\n");
        match blocks.iter_mut().find(|(s, _)| *s == selector) {
            Some((_, body)) => body.push_str(&line),
            None => blocks.push((selector, line)),
        }
    }
    for (selector, body) in blocks {
        // `.key:active` of one key is written `.key[name="W"]:active`.
        let (base, state) = selector.split_at(selector.find(':').unwrap_or(selector.len()));
        out.push_str(&format!("\n{base}{suffix}{state} {{\n{body}}}\n"));
    }
}

/// CSS string escapes for what would end the string, the declaration or the block early.
fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '"' | '\\' | ';' | '{' | '}' | '\n' => format!("\\{:X} ", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}

fn unescape(text: &str) -> String {
    let mut parts = text.split('\\');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let hex: String = part.chars().take_while(char::is_ascii_hexdigit).collect();
        match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
            Some(c) => {
                out.push(c);
                let rest = &part[hex.len()..];
                out.push_str(rest.strip_prefix(' ').unwrap_or(rest));
            }
            None => out.push_str(part),
        }
    }
    out
}

/// Reads a style file into a widget table (`widget`, `style`, options). `drawing` loads an SVG that
/// sits next to it.
pub fn parse(css: &str, drawing: impl Fn(&str) -> Result<String, String>) -> Result<Value, String> {
    let css = strip_comments(css)?;
    let mut node = Map::new();
    let mut widget = None;
    let mut rest = css.as_str();
    let line_of = |at: &str| css[..css.len() - at.len()].matches('\n').count() + 1;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let line = line_of(rest);
        let (selector, body) = rest
            .split_once('{')
            .ok_or_else(|| format!("line {line}: expected `{{`"))?;
        let selector = selector.trim();
        let (body, after) = body
            .split_once('}')
            .ok_or_else(|| format!("line {line}: `}}` is missing"))?;
        // `[name="KeyW"]` or `[button="Mouse1"]` picks one key or button.
        let (selector, own) = match selector.split_once('[') {
            Some((base, rest)) => {
                let (attribute, state) = rest
                    .split_once(']')
                    .ok_or_else(|| format!("line {line}: `]` is missing"))?;
                let (attribute, name) = attribute
                    .split_once('=')
                    .ok_or_else(|| format!("line {line}: use [name=\"KeyW\"]"))?;
                let expected = if base.starts_with(".mouse") {
                    "button"
                } else {
                    "name"
                };
                if attribute.trim() != expected {
                    return Err(format!("line {line}: use [{expected}=...] here"));
                }
                let name = name.trim().trim_matches(['"', '\'']).to_owned();
                (format!("{base}{state}"), Some(name))
            }
            None => (selector.to_owned(), None),
        };
        let selector = selector.as_str();
        let kind = if selector.starts_with(".mouse") {
            "mouse"
        } else if selector.starts_with(".key") {
            "keyboard"
        } else {
            return Err(format!(
                "line {line}: unknown selector {selector:?} (use .key or .mouse, with :active or :released)"
            ));
        };
        if *widget.get_or_insert(kind) != kind {
            return Err(format!("line {line}: one file styles one widget"));
        }
        let rules = if kind == "mouse" { MOUSE } else { KEYBOARD };
        if !rules.iter().any(|r| r.0 == selector) {
            return Err(format!("line {line}: unknown selector {selector:?}"));
        }
        // A single key's options go to its own table.
        let mut one = Map::new();
        for declaration in body.split(';') {
            let declaration = declaration.trim();
            if declaration.is_empty() {
                continue;
            }
            let at = line_of(&rest[rest.find(declaration).unwrap_or(0)..]);
            let fail = |why: String| format!("line {at}: {why}");
            let (property, value) = declaration
                .split_once(':')
                .ok_or_else(|| fail(format!("{declaration:?} has no `:`")))?;
            let (property, value) = (property.trim().to_lowercase(), value.trim());
            match &own {
                Some(_) if property == "content" => {
                    let text = unescape(value.trim_matches(['"', '\'']));
                    one.insert("label".into(), text.into());
                }
                Some(_) => {
                    declare(&mut one, rules, selector, &property, value, &drawing).map_err(fail)?;
                }
                None => {
                    declare(&mut node, rules, selector, &property, value, &drawing)
                        .map_err(fail)?;
                }
            }
        }
        if let Some(name) = own {
            // A gradient written as one color leaves no second color behind.
            let parts = if kind == "mouse" { "buttons" } else { "keys" };
            let table = node.entry(parts).or_insert_with(|| json!({}));
            let entry = table
                .as_object_mut()
                .map(|t| t.entry(name).or_insert_with(|| json!({})));
            if let Some(Value::Object(entry)) = entry {
                entry.extend(one);
            }
        }
        rest = after;
    }
    let widget = widget.ok_or("the file has no .key or .mouse block")?;
    node.insert("widget".into(), widget.into());
    node.entry("style")
        .or_insert_with(|| if widget == "mouse" { "base" } else { "classic" }.into());
    Ok(Value::Object(node))
}

fn declare(
    node: &mut Map<String, Value>,
    rules: &[Rule],
    selector: &str,
    property: &str,
    value: &str,
    drawing: &impl Fn(&str) -> Result<String, String>,
) -> Result<(), String> {
    // The preset the file starts from.
    if property == "--base" {
        node.insert("style".into(), value.into());
        return Ok(());
    }
    // The usual shorthands.
    if property == "border" {
        for part in words(value) {
            if part == "solid" {
                continue;
            }
            let longhand = if number(part).is_ok() {
                "border-width"
            } else {
                "border-color"
            };
            declare(node, rules, selector, longhand, part, drawing)?;
        }
        return Ok(());
    }
    if property == "font" {
        let mut family = Vec::new();
        for part in words(value) {
            if part == "bold" || part == "normal" {
                declare(node, rules, selector, "font-weight", part, drawing)?;
            } else if number(part).is_ok() {
                declare(node, rules, selector, "font-size", part, drawing)?;
            } else {
                family.push(part);
            }
        }
        if !family.is_empty() {
            let family = family.join(" ");
            declare(node, rules, selector, "font-family", &family, drawing)?;
        }
        return Ok(());
    }
    let property = match property {
        "height" => "width",
        "background-color" => "background",
        "clip-path" | "--shape" | "border-radius" | "width" => property,
        other => other,
    };
    let &(_, _, key, kind) = rules
        .iter()
        .find(|r| r.0 == selector && r.1 == property)
        .ok_or_else(|| format!("{selector} has no property {property:?}"))?;
    match kind {
        Color => {
            node.insert(key.into(), color(value)?);
        }
        Fill(second) => {
            let (top, bottom) = match function(value, "linear-gradient") {
                Some(inner) => {
                    let mut colors = list(inner);
                    // `to bottom` or `180deg` is the only direction drawn.
                    if colors.len() == 3 && ["to bottom", "180deg"].contains(&colors[0]) {
                        colors.remove(0);
                    }
                    let [top, bottom] = colors[..] else {
                        return Err("linear-gradient takes a top and a bottom color".into());
                    };
                    (color(top)?, color(bottom)?)
                }
                None => (color(value)?, json!([0, 0, 0, 0])),
            };
            node.insert(key.into(), top);
            node.insert(second.into(), bottom);
        }
        Number => {
            node.insert(key.into(), number(value)?.into());
        }
        Word => {
            let word = value
                .split(',')
                .next()
                .unwrap_or(value)
                .trim_matches(['"', '\'', ' '])
                .to_lowercase()
                .replace(' ', "-");
            node.insert(key.into(), word.into());
        }
        Bold => {
            let bold = match value {
                "bold" | "700" | "800" | "900" => true,
                "normal" | "400" => false,
                _ => return Err(format!("font-weight is bold or normal, not {value:?}")),
            };
            node.insert(key.into(), bold.into());
        }
        Polygon => {
            let inner = function(value, "polygon").ok_or("clip-path takes polygon(x% y%, ...)")?;
            let points = list(inner)
                .into_iter()
                .map(|pair| {
                    let [x, y] = words(pair)[..] else {
                        return Err(format!("a point is `x% y%`, not {pair:?}"));
                    };
                    let part = |v: &str| number(v.trim_end_matches('%'));
                    Ok(json!([part(x)?, part(y)?]))
                })
                .collect::<Result<Vec<_>, String>>()?;
            if points.len() < 3 {
                return Err("a polygon needs at least 3 points".into());
            }
            node.insert(key.into(), points.into());
            node.insert("shape".into(), "custom".into());
        }
        Shadow(blur) => {
            let parts = words(value);
            let [x, y, size, shade] = parts[..] else {
                return Err("box-shadow is `0 0 8px color`".into());
            };
            if number(x)? != 0.0 || number(y)? != 0.0 {
                return Err("the glow can't be shifted: start box-shadow with `0 0`".into());
            }
            node.insert(blur.into(), number(size)?.into());
            node.insert(key.into(), color(shade)?);
        }
        Drawing => {
            let file = function(value, "url")
                .ok_or("--drawing takes url(\"mouse.svg\")")?
                .trim_matches(['"', '\'']);
            if file.contains(['/', '\\', ':']) {
                return Err("the drawing must be a file next to the style".into());
            }
            node.insert(key.into(), drawing(file)?.into());
        }
    }
    Ok(())
}

fn strip_comments(css: &str) -> Result<String, String> {
    let mut out = String::with_capacity(css.len());
    let mut rest = css.trim_start_matches('\u{feff}');
    while let Some((before, comment)) = rest.split_once("/*") {
        out.push_str(before);
        let (inside, after) = comment
            .split_once("*/")
            .ok_or("a comment is never closed")?;
        // Keep the line breaks, so errors still point at the right line.
        out.extend(inside.chars().filter(|c| *c == '\n'));
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// `name(inner)` → `inner`.
fn function<'a>(value: &'a str, name: &str) -> Option<&'a str> {
    value
        .strip_prefix(name)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
        .map(str::trim)
}

/// Split on commas outside parentheses.
fn list(value: &str) -> Vec<&str> {
    split(value, |c| c == ',')
}

/// Split on spaces outside parentheses.
fn words(value: &str) -> Vec<&str> {
    split(value, char::is_whitespace)
}

fn split(value: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let mut depth = 0;
    value
        .split(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0 && at(c)
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

fn number(value: &str) -> Result<f64, String> {
    value
        .strip_suffix("px")
        .unwrap_or(value)
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{value:?} is not a number"))
}

/// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()` or a basic name.
fn color(value: &str) -> Result<Value, String> {
    let bad = || format!("{value:?} is not a color");
    let lower = value.to_lowercase();
    if let Some((_, c)) = NAMED.iter().find(|(n, _)| *n == lower) {
        return Ok(json!(c));
    }
    if let Some(hex) = lower.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let digits: Vec<u8> = hex
            .chars()
            .filter_map(|c| c.to_digit(16).map(|d| d as u8))
            .collect();
        let mut c: Vec<u8> = match digits.len() {
            3 | 4 => digits.iter().map(|d| d * 17).collect(),
            6 | 8 => digits.chunks(2).map(|p| p[0] * 16 + p[1]).collect(),
            _ => return Err(bad()),
        };
        c.resize_with(4, || 255);
        return Ok(json!(c));
    }
    let inner = function(&lower, "rgba")
        .or_else(|| function(&lower, "rgb"))
        .ok_or_else(bad)?;
    let parts = list(inner);
    if !(3..=4).contains(&parts.len()) {
        return Err(bad());
    }
    let mut c = [255u8; 4];
    for (i, part) in parts.iter().enumerate() {
        let n = number(part).map_err(|_| bad())?;
        // The fourth is opacity, 0 to 1.
        c[i] = (if i == 3 { n * 255.0 } else { n })
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    Ok(json!(c))
}

/// `[r, g, b]` or `[r, g, b, a]` as `#rrggbb[aa]`.
fn color_text(value: &Value) -> Option<String> {
    let c = value.as_array()?;
    let mut out = String::from("#");
    for (i, part) in c.iter().enumerate() {
        let part = part.as_u64()?;
        if i < 3 || part != 255 {
            out.push_str(&format!("{part:02x}"));
        }
    }
    (c.len() >= 3).then_some(out)
}

fn number_text(value: &Value) -> String {
    let n = value.as_f64().unwrap_or_default();
    format!("{}", (n * 100.0).round() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::style::{KeyboardStyle, MouseStyle, Preset, take};

    fn no_drawing(_: &str) -> Result<String, String> {
        Err("none".into())
    }

    fn reread<P: Preset>(widget: &str, look: &P::Look) -> Value {
        let css = write(widget, &serde_json::to_value(look).unwrap(), None);
        let mut node = parse(&css, no_drawing).unwrap_or_else(|e| panic!("{e}\n{css}"));
        let map = node.as_object_mut().unwrap();
        assert_eq!(map.remove("widget").unwrap(), widget);
        let mut table = toml::Table::try_from(node).unwrap();
        let (_, look) = take::<P>(&mut table).unwrap();
        assert!(table.is_empty(), "{table}");
        serde_json::to_value(look).unwrap()
    }

    #[test]
    fn every_preset_survives_css() {
        for p in KeyboardStyle::ALL {
            let look = p.look();
            let mut want = serde_json::to_value(&look).unwrap();
            let got = reread::<KeyboardStyle>("keyboard", &look);
            // Points aren't written for named shapes.
            want["points"] = got["points"].clone();
            // A key's table may spell the same look differently: compare the keys as drawn.
            let back: crate::profile::style::KeyStyle =
                serde_json::from_value(got.clone()).unwrap();
            for name in look.keys.keys() {
                let (a, label_a) = look.for_key(name).unwrap();
                let (b, label_b) = back.for_key(name).unwrap();
                let drawn = |s: Option<crate::profile::style::KeyStyle>| {
                    s.map(|s| {
                        (
                            s.key_color,
                            s.key_color_2,
                            s.label_color,
                            s.edge_color,
                            s.bevel,
                        )
                    })
                };
                assert_eq!((drawn(a), label_a), (drawn(b), label_b), "{p:?} {name}");
            }
            assert_eq!(back.keys.len(), look.keys.len(), "{p:?}");
            want["keys"] = got["keys"].clone();
            assert_eq!(got, want, "{p:?}");
        }
        for p in MouseStyle::ALL {
            let look = p.look();
            assert_eq!(
                reread::<MouseStyle>("mouse", &look),
                serde_json::to_value(&look).unwrap(),
                "{p:?}"
            );
        }
    }

    #[test]
    fn hand_written_css_reads() {
        let node = parse(
            r#"/* mine */
            .key {
              --base: neon;
              background: linear-gradient(to bottom, #222, rgba(0, 0, 0, 0.5));
              border: 2px solid red;
              font: bold 18px "Segoe UI";
              clip-path: polygon(0% 0%, 100% 0%, 50% 100%);
            }
            .key:active { box-shadow: 0 0 8px #0af; }"#,
            no_drawing,
        )
        .unwrap();
        assert_eq!(node["style"], "neon");
        assert_eq!(node["key_color"], json!([34, 34, 34, 255]));
        assert_eq!(node["key_color_2"], json!([0, 0, 0, 128]));
        assert_eq!(node["outline_color"], json!([255, 0, 0, 255]));
        assert_eq!(node["border_width"], 2.0);
        assert_eq!(node["font"], "segoe-ui");
        assert_eq!(node["bold"], true);
        assert_eq!(node["shape"], "custom");
        assert_eq!(node["points"][2], json!([50.0, 100.0]));
        assert_eq!(node["glow_size"], 8.0);
        assert_eq!(node["glow_color"], json!([0, 170, 255, 255]));
    }

    #[test]
    fn single_keys_and_buttons_read() {
        let node = parse(
            r#".key { color: white; }
            .key[name="KeyW"] { background: red; content: "go\3B "; }
            .key[name="KeyW"]:active { background: blue; }"#,
            no_drawing,
        )
        .unwrap();
        assert_eq!(node["keys"]["KeyW"]["key_color"], json!([255, 0, 0, 255]));
        assert_eq!(
            node["keys"]["KeyW"]["pressed_color"],
            json!([0, 0, 255, 255])
        );
        assert_eq!(node["keys"]["KeyW"]["label"], "go;");
        let mouse = parse(
            r#".mouse[button="Mouse2"]:active { background: #0f0; }"#,
            no_drawing,
        )
        .unwrap();
        assert_eq!(
            mouse["buttons"]["Mouse2"]["pressed_color"],
            json!([0, 255, 0, 255])
        );
        assert_eq!(unescape(&escape("a\"b;{c}\nd")), "a\"b;{c}\nd");
    }

    #[test]
    fn mistakes_name_their_line() {
        for (css, part) in [
            (".key {\n  colour: red;\n}", "line 2"),
            (".key { color: reddish; }", "not a color"),
            (".button { color: red; }", "unknown selector"),
            (".key { color: red; } .mouse { color: red; }", "one widget"),
            (
                ".mouse { --drawing: url(\"../x.svg\"); }",
                "next to the style",
            ),
            ("", "no .key or .mouse"),
            (".key { color: red;", "missing"),
        ] {
            let error = parse(css, no_drawing).unwrap_err();
            assert!(error.contains(part), "{css:?} → {error}");
        }
    }
}
