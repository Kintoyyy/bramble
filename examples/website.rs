//! Writes what the website's keyboard is made of: the real keys, themes and words.
//! Usage: cargo run --example website -- docs/data.js

use bramble::hold::others;
use bramble::layout::{Action, Control, Layout, Mode, PlacedKey, Rect, Zone, window_size};
use bramble::settings::{Item, Settings};
use bramble::theme::{Ink, Theme, ThemeId};
use std::fmt::Write;

fn text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn css((hex, a): Ink) -> String {
    let c = |s: u32| (hex >> s) & 0xFF;
    if a >= 1.0 { format!("\"#{hex:06x}\"") } else { format!("\"rgb({} {} {} / {:.3})\"", c(16), c(8), c(0), a) }
}

fn rect(r: Rect) -> String {
    format!("[{:.1},{:.1},{:.1},{:.1}]", r.x, r.y, r.w, r.h)
}

/// The same key has the same name in every mode, so that it can move there.
fn key(k: &PlacedKey, before: &mut Vec<String>) -> String {
    let what = match k.key.action {
        Action::Control(Control::Mode(m)) => format!("{m:?}").to_lowercase(),
        Action::Control(c) => format!("{c:?}").to_lowercase(),
        _ if k.zone == Zone::Bar => k.key.name.to_lowercase(),
        Action::Mod(m) => format!("{m:?}").to_lowercase(),
        Action::Key(vk) => format!("vk{vk}"),
        a => format!("{a:?}"),
    };
    let times = before.iter().filter(|b| **b == what).count();
    let mut out = format!("{{id:{},r:{}", text(&format!("{what}.{times}")), rect(k.face));
    let mut add = |name: &str, value: &str| {
        if !value.is_empty() {
            _ = write!(out, ",{name}:{}", text(value));
        }
    };
    let icon = k.key.label.chars().next().filter(|c| ('\u{E000}'..'\u{F900}').contains(c));
    add("t", if icon.is_some() { "" } else { k.key.label });
    add("i", &icon.map_or(String::new(), |c| format!("{:x}", c as u32)));
    add("s", k.key.shift);
    // What Fn makes of it, if that is a character.
    add("f", if k.key.fn_label.len() == 1 { k.key.fn_label } else { "" });
    add("n", k.key.name);
    add("c", &k.key.char().map_or(String::new(), String::from));
    add("h", &others(&k.key, false, false).iter().collect::<String>());
    if k.zone == Zone::Bar {
        out += ",bar:1";
    }
    before.push(what);
    out + "}"
}

fn main() -> std::io::Result<()> {
    let path = std::env::args().nth(1).expect("where to write it");
    let mut js = String::from("// Made by `cargo run --example website -- docs/data.js`. Do not edit.\nconst BRAMBLE = {\nmodes: {\n");
    let modes = [("full", Mode::Full), ("split", Mode::Split), ("mini", Mode::Mini)];
    // Each of them with the trackpad and without.
    for (name, mode, on) in modes.into_iter().flat_map(|(n, m)| [(n.to_string(), m, 1), (format!("{n}_bare"), m, 0)]) {
        let s = Settings { mode, ..Settings::default() }.with(Item::Trackpad, on);
        let (w, h) = window_size(&s, 1280, 2048, 1.0);
        let l = Layout::new(&s, false, w as f32, h as f32, 1280.0, 1.0);
        let mut before = Vec::new();
        let keys: Vec<_> = l.keys.iter().map(|k| key(k, &mut before)).collect();
        let pad = l.pad.map_or(String::new(), |p| {
            let wheel = p.wheel.map_or("null".into(), |w| rect(w.face));
            format!("pad:{},left:{},right:{},wheel:{wheel},", rect(p.surface), rect(p.left), rect(p.right))
        });
        let grip = l.grip.map_or(String::new(), |g| format!("grip:{},", rect(g)));
        _ = writeln!(js, "{name}: {{w:{w},h:{h},strip:{},{pad}{grip}keys:[\n{}]}},", rect(l.strip), keys.join(",\n"));
    }
    js += "},\nthemes: [\n";
    for id in ThemeId::ALL {
        let accent = Settings::default().accent(id);
        let t = Theme::new(id, accent);
        let solid = |hex| css((hex, 1.0));
        let (active, down) = (t.active(), t.pressed(t.key, 1.0));
        _ = writeln!(
            js,
            "{{name:{},style:{},bg:{},key:{},special:{},rim:{},shadow:{},letter:{},legend:{},accent:{},accentText:{},onAccent:{},enter:{},active:{},onActive:{},down:{},onDown:{},locked:{},textShadow:{}}},",
            text(id.name()),
            text(&format!("{:?}", t.style).to_lowercase()),
            css(t.background),
            css(t.key),
            css(t.special),
            css(t.rim[0]),
            t.shadow,
            solid(t.letter),
            solid(t.legend),
            solid(accent),
            solid(t.accent_text),
            solid(t.on_accent),
            css(t.accent_ink()),
            css(active),
            solid(t.on(active)),
            css(down),
            solid(t.on(down)),
            solid(t.locked),
            t.text_shadow
        );
    }
    let words: Vec<_> = include_str!("../src/words.txt").split_whitespace().collect();
    _ = write!(js, "],\n// The most common ones first.\nwords: {}\n}};\n", text(&words.join(" ")));
    std::fs::write(path, js)
}
