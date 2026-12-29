//! Looks. `Style` picks how things are drawn; the rest is colour.
//!
//! A theme of one's own is a `Recipe`, kept as a small text file that can be edited by hand,
//! shared or backed up. Everything else a `Theme` needs follows from the recipe.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    #[default]
    Modern,
    Light,
    Glass,
    Clear,
    BlackBerry,
    Onyx,
    Midnight,
    Ocean,
    Forest,
    Terminal,
    Sunset,
    Aurora,
    Ice,
    Sakura,
    Sand,
}

impl ThemeId {
    pub const ALL: [ThemeId; 15] = {
        use ThemeId::*;
        [Modern, Light, Glass, Clear, BlackBerry, Onyx, Midnight, Ocean, Forest, Terminal, Sunset, Aurora, Ice, Sakura, Sand]
    };
    pub const NAMES: [&str; 15] = [
        "Modern", "Light", "Glass", "Clear", "BlackBerry", "Onyx", "Midnight", "Ocean", "Forest", "Terminal", "Sunset", "Aurora", "Ice",
        "Sakura", "Sand",
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// The themes that are a palette of their own. The first five go with any accent.
    fn palette(self) -> Option<Recipe> {
        let flat = |background, key, special, letter, legend, accent, edge, shadow| Recipe {
            style: Style::Flat,
            background: (background, 1.0),
            key: (key, 1.0),
            special: (special, 1.0),
            letter,
            legend,
            accent,
            edge,
            shadow,
        };
        Some(match self {
            ThemeId::Onyx => flat(0x000000, 0x1F1F22, 0x101012, 0xFFFFFF, 0x9DA0A8, 0xE4E6EB, 0.10, 0.0),
            ThemeId::Midnight => flat(0x0B1026, 0x27305C, 0x1A2145, 0xF4F6FF, 0xA9B3DA, 0xF2B84B, 0.08, 0.30),
            ThemeId::Ocean => flat(0x06202B, 0x17495C, 0x0E3341, 0xF1FBFF, 0x9CC8D6, 0x35C9DB, 0.10, 0.30),
            ThemeId::Forest => flat(0x0F1D15, 0x2A4A37, 0x1B3325, 0xF3FAF2, 0xA7C8AF, 0x9CCC4B, 0.08, 0.30),
            ThemeId::Terminal => flat(0x050805, 0x0F1B12, 0x0A120C, 0x5CF28A, 0x45B56B, 0x39E075, 0.16, 0.0),
            ThemeId::Sunset => flat(0x2B1230, 0x5B2A4E, 0x411C3E, 0xFFF3EC, 0xE3AFBE, 0xFF8A4C, 0.10, 0.30),
            ThemeId::Sakura => flat(0xF7DCE5, 0xFFFFFF, 0xF1C4D3, 0x3A1424, 0x84445B, 0xD9487D, 0.60, 0.18),
            ThemeId::Sand => flat(0xE9DDCB, 0xFFFBF3, 0xD5C5AC, 0x2E2317, 0x67543E, 0xB8602A, 0.60, 0.20),
            ThemeId::Aurora => Recipe {
                style: Style::Frosted,
                background: (0x1B1145, 0.52),
                key: (0xB8A6FF, 0.24),
                special: (0x7FE0D0, 0.14),
                letter: 0xFFFFFF,
                legend: 0xD9E2F5,
                accent: 0x2FBF94,
                edge: 0.46,
                shadow: 0.0,
            },
            ThemeId::Ice => Recipe {
                style: Style::Frosted,
                background: (0xE6F0FA, 0.70),
                key: (0xFFFFFF, 0.66),
                special: (0xFFFFFF, 0.34),
                letter: 0x0F1720,
                legend: 0x3F4B59,
                accent: 0x2F7DE1,
                edge: 0.75,
                shadow: 0.0,
            },
            _ => return None,
        })
    }

    /// The accent that belongs to the theme, if it has one of its own.
    pub fn accent(self) -> Option<u32> {
        self.palette().map(|p| p.accent)
    }
}

/// Same order as the "Accent color" setting.
pub const ACCENTS: [u32; 6] = [0x4C8DFF, 0x14A899, 0x35A85F, 0x8B6CF2, 0xE8558F, 0xE97B2E];

/// Colour and opacity.
pub type Ink = (u32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Solid colours.
    Flat,
    /// Blurred background with light-catching edges.
    Frosted,
    /// See straight through the window.
    Clear,
    /// Glossy caps and chrome.
    Sculpted,
}

impl Style {
    pub const ALL: [Style; 4] = [Style::Flat, Style::Frosted, Style::Clear, Style::Sculpted];

    pub fn name(self) -> &'static str {
        match self {
            Style::Flat => "Solid",
            Style::Frosted => "Frosted",
            Style::Clear => "See-through",
            Style::Sculpted => "Glossy",
        }
    }

    /// Whether anything behind the window shows.
    pub fn glassy(self) -> bool {
        matches!(self, Style::Frosted | Style::Clear)
    }
}

/// What Glass and Clear have behind their keys. The order is that of the setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behind {
    /// Whatever is there, as it is.
    Nothing,
    /// The same, blurred.
    Blur,
    /// A dark tint, over a blur for Glass.
    Tint,
}

impl Behind {
    pub const ALL: [Behind; 3] = [Behind::Nothing, Behind::Blur, Behind::Tint];
}

/// What can be chosen about a theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    pub style: Style,
    pub background: Ink,
    pub key: Ink,
    pub special: Ink,
    pub letter: u32,
    pub legend: u32,
    pub accent: u32,
    /// How bright the edge of a key is, 0 to 1.
    pub edge: f32,
    pub shadow: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub style: Style,
    pub background: Ink,
    pub key: Ink,
    pub special: Ink,
    pub rim: [Ink; 2],
    pub shadow: f32,
    pub letter: u32,
    pub legend: u32,
    pub accent: u32,
    /// Accent for small text and icons, readable on `special`.
    pub accent_text: u32,
    /// Text on something filled with the accent.
    pub on_accent: u32,
    pub locked: u32,
    /// Dark outline behind letters, for themes with anything at all behind them.
    pub text_shadow: f32,
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let c = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    c(16) | c(8) | c(0)
}

fn luminance(hex: u32) -> f32 {
    let c = |s: u32| {
        let v = ((hex >> s) & 0xFF) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
}

/// From 1 (the same) to 21 (black on white); 4.5 is comfortable for small text.
pub fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Hue 0 to 360, the others 0 to 1.
pub fn to_hsv(hex: u32) -> (f32, f32, f32) {
    let c = |s: u32| ((hex >> s) & 0xFF) as f32 / 255.0;
    let (r, g, b) = (c(16), c(8), c(0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = match () {
        _ if d == 0.0 => 0.0,
        _ if max == r => (g - b) / d,
        _ if max == g => (b - r) / d + 2.0,
        _ => (r - g) / d + 4.0,
    };
    ((hue * 60.0).rem_euclid(360.0), if max > 0.0 { d / max } else { 0.0 }, max)
}

pub fn from_hsv(hue: f32, saturation: f32, value: f32) -> u32 {
    let c = |n: f32| {
        let k = (n + hue / 60.0) % 6.0;
        let v = value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0);
        (v * 255.0).round() as u32
    };
    c(5.0) << 16 | c(3.0) << 8 | c(1.0)
}

/// Outline of light letters. The less is known about what is behind them, the more they need it.
fn glow(style: Style) -> f32 {
    match style {
        Style::Frosted => 0.25,
        Style::Clear => 0.7,
        _ => 0.0,
    }
}

fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    (mix(a.0, b.0, t), a.1 + (b.1 - a.1) * t)
}

impl Theme {
    pub fn new(id: ThemeId, accent: u32) -> Self {
        if let Some(palette) = id.palette() {
            return Self::of(&Recipe { accent, ..palette });
        }
        let modern = Theme {
            style: Style::Flat,
            background: (0x17181C, 1.0),
            key: (0x3A3D44, 1.0),
            special: (0x282A30, 1.0),
            rim: [(0xFFFFFF, 0.07), (0xFFFFFF, 0.0)],
            shadow: 0.32,
            letter: 0xFFFFFF,
            legend: 0xA4A9B4,
            accent,
            accent_text: mix(accent, 0xFFFFFF, 0.38),
            on_accent: 0xFFFFFF,
            locked: 0xFF6B5E,
            text_shadow: 0.0,
        };
        match id {
            ThemeId::Modern => modern,
            ThemeId::Light => Theme {
                background: (0xDCDFE5, 1.0),
                key: (0xFFFFFF, 1.0),
                special: (0xBFC5CF, 1.0),
                rim: [(0xFFFFFF, 0.6), (0xFFFFFF, 0.0)],
                shadow: 0.24,
                letter: 0x111318,
                legend: 0x59606D,
                accent_text: mix(accent, 0x000000, 0.42),
                locked: 0xC5221F,
                ..modern
            },
            ThemeId::Glass => Theme {
                style: Style::Clear,
                background: (0x0D1220, 0.0),
                key: (0xFFFFFF, 0.20),
                special: (0xFFFFFF, 0.10),
                rim: [(0xFFFFFF, 0.46), (0xFFFFFF, 0.06)],
                shadow: 0.0,
                legend: 0xD5DCE8,
                accent_text: mix(accent, 0xFFFFFF, 0.75),
                locked: 0xFF9085,
                text_shadow: glow(Style::Clear),
                ..modern
            },
            ThemeId::Clear => Theme {
                style: Style::Clear,
                background: (0x05070C, 0.0),
                key: (0x10141C, 0.42),
                special: (0x10141C, 0.26),
                rim: [(0xFFFFFF, 0.50), (0xFFFFFF, 0.18)],
                shadow: 0.0,
                legend: 0xE2E7F0,
                accent_text: mix(accent, 0xFFFFFF, 0.75),
                locked: 0xFF9085,
                text_shadow: glow(Style::Clear),
                ..modern
            },
            ThemeId::BlackBerry => Theme {
                style: Style::Sculpted,
                background: (0x050506, 1.0),
                key: (0x35373B, 1.0),
                letter: 0xF6F6F4,
                legend: 0xB9BEC6,
                locked: 0xFF3B30,
                ..modern
            },
            _ => modern,
        }
    }

    /// Glass or Clear with something else behind the keys. The others stay as they are.
    pub fn backed(self, id: ThemeId, behind: Behind) -> Self {
        let (style, solid) = match (id, behind) {
            (ThemeId::Glass | ThemeId::Clear, Behind::Blur) => (Style::Frosted, 0.0),
            (ThemeId::Glass, Behind::Tint) => (Style::Frosted, 0.42),
            (ThemeId::Clear, Behind::Tint) => (Style::Clear, 0.16),
            _ => return self,
        };
        Theme { style, background: (self.background.0, solid), text_shadow: glow(style), ..self }
    }

    pub fn of(r: &Recipe) -> Self {
        let solid = |ink: Ink| if r.style.glassy() { ink } else { (ink.0, 1.0) };
        let dark_letters = luminance(r.letter) < 0.18;
        // Something colourful that stays readable: the accent, moved towards the letters.
        let accent_text = (0..=10)
            .map(|i| mix(r.accent, r.letter, i as f32 / 10.0))
            .find(|c| contrast(*c, over(r.special, r.background)) >= 4.5)
            .unwrap_or(r.letter);
        Theme {
            style: r.style,
            background: solid(r.background),
            key: r.key,
            special: r.special,
            rim: [(0xFFFFFF, r.edge), (0xFFFFFF, r.edge * if r.style.glassy() { 0.25 } else { 0.0 })],
            shadow: r.shadow,
            letter: r.letter,
            legend: r.legend,
            accent: r.accent,
            accent_text,
            on_accent: if contrast(0xFFFFFF, r.accent) < 2.7 { 0x111318 } else { 0xFFFFFF },
            locked: if dark_letters { 0xC5221F } else { 0xFF6B5E },
            text_shadow: if dark_letters { 0.0 } else { glow(r.style) },
        }
    }

    pub fn recipe(&self) -> Recipe {
        Recipe {
            style: self.style,
            background: self.background,
            key: self.key,
            special: self.special,
            letter: self.letter,
            legend: self.legend,
            accent: self.accent,
            edge: self.rim[0].1,
            shadow: self.shadow,
        }
    }

    pub fn sculpted(&self) -> bool {
        self.style == Style::Sculpted
    }

    pub fn accent_ink(&self) -> Ink {
        (self.accent, if self.style.glassy() { 0.72 } else { 1.0 })
    }

    /// A key that is `amount` pressed, starting from `rest`.
    pub fn pressed(&self, rest: Ink, amount: f32) -> Ink {
        blend(rest, (mix(self.accent, 0xFFFFFF, 0.12), 0.95), amount)
    }

    /// Text and icons on something filled with the accent or a tint of it.
    pub fn on(&self, fill: Ink) -> u32 {
        let below = over(fill, self.background);
        let stands_out = |hex: u32| contrast(hex, below);
        if stands_out(self.on_accent) >= 3.0 || stands_out(self.on_accent) >= stands_out(self.letter) { self.on_accent } else { self.letter }
    }

    /// A modifier or Select that is on.
    pub fn active(&self) -> Ink {
        blend(self.special, self.accent_ink(), 0.55)
    }
}

/// What a see-through colour looks like on top of another. Behind glass there may be anything,
/// so a middle grey stands in for it.
pub fn over(top: Ink, below: Ink) -> u32 {
    mix(mix(0x606060, below.0, below.1), top.0, top.1)
}

impl Recipe {
    /// How well the letters stand out from the keys; see `contrast`.
    pub fn legible(&self) -> f32 {
        [self.key, self.special].map(|k| contrast(self.letter, over(k, self.background))).into_iter().fold(21.0, f32::min)
    }

    fn parse(text: &str) -> Self {
        let mut r = Theme::new(ThemeId::Modern, ACCENTS[0]).recipe();
        let hex = |v: &str| u32::from_str_radix(v.trim_start_matches('#'), 16).ok().filter(|n| *n <= 0xFFFFFF);
        let percent = |v: &str| v.trim_end_matches('%').parse::<f32>().ok().map(|p| p.clamp(0.0, 100.0) / 100.0);
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, value) = (key.trim().to_lowercase(), value.trim());
            let mut words = value.split_whitespace();
            let first = words.next().unwrap_or_default();
            let color = hex(first);
            let mut ink = |old: Ink| color.map_or(old, |c| (c, words.next().and_then(percent).unwrap_or(1.0)));
            match &key[..] {
                "style" => r.style = Style::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(value)).unwrap_or(r.style),
                "background" => r.background = ink(r.background),
                "letter_keys" => r.key = ink(r.key),
                "other_keys" => r.special = ink(r.special),
                "letters" => r.letter = color.unwrap_or(r.letter),
                "small_labels" => r.legend = color.unwrap_or(r.legend),
                "accent" => r.accent = color.unwrap_or(r.accent),
                "edge" => r.edge = percent(first).unwrap_or(r.edge),
                "shadow" => r.shadow = percent(first).unwrap_or(r.shadow),
                _ => {}
            }
        }
        r
    }

    fn format(&self) -> String {
        let ink = |(hex, a): Ink| format!("#{hex:06X} {:.0}%", a * 100.0);
        format!(
            "# Bramble theme. The percentages say how solid something is.\n\
             # style is one of: Solid, Frosted, See-through, Glossy\n\
             style = {}\nbackground = {}\nletter_keys = {}\nother_keys = {}\n\
             letters = #{:06X}\nsmall_labels = #{:06X}\naccent = #{:06X}\nedge = {:.0}%\nshadow = {:.0}%\n",
            self.style.name(),
            ink(self.background),
            ink(self.key),
            ink(self.special),
            self.letter,
            self.legend,
            self.accent,
            self.edge * 100.0,
            self.shadow * 100.0,
        )
    }
}

/// A theme someone made; its name is the name of its file.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnTheme {
    pub name: String,
    pub recipe: Recipe,
}

/// More would not fit on the screen.
pub const MAX_OWN: usize = 9;

impl OwnTheme {
    fn path(folder: &Path, name: &str) -> PathBuf {
        folder.join(format!("{name}.txt"))
    }

    pub fn load_all(folder: &Path) -> Vec<Self> {
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
        let mut all: Vec<_> = files
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")))
            .filter_map(|p| {
                let name = p.file_stem()?.to_str()?.to_string();
                Some(Self { name, recipe: Recipe::parse(&std::fs::read_to_string(&p).ok()?) })
            })
            .collect();
        all.sort_by_key(|t| t.name.to_lowercase());
        all.truncate(MAX_OWN);
        all
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(Self::path(folder, &self.name), self.recipe.format())
    }

    pub fn delete(folder: &Path, name: &str) {
        let _ = std::fs::remove_file(Self::path(folder, name));
    }

    /// "My Glass", "My Glass 2" and so on, whichever is free.
    pub fn free_name(from: &str, taken: &[OwnTheme]) -> String {
        let from = from.trim_start_matches("My ").trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        let name = |i: usize| if i == 1 { format!("My {from}") } else { format!("My {from} {i}") };
        (1..).map(name).find(|n| taken.iter().all(|t| !t.name.eq_ignore_ascii_case(n))).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_readable_in_every_accent() {
        for id in [ThemeId::Modern, ThemeId::Light] {
            for accent in ACCENTS {
                let t = Theme::new(id, accent);
                for cap in [t.key.0, t.special.0] {
                    for (ink, least) in [(t.letter, 7.0), (t.legend, 3.0), (t.accent_text, 3.0)] {
                        let (a, b) = (luminance(cap), luminance(ink));
                        let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                        assert!(contrast >= least, "{id:?}/{accent:06X}: {ink:06X} on {cap:06X} is {contrast:.1}");
                    }
                }
            }
        }
    }

    #[test]
    fn palettes_are_readable_and_each_is_different() {
        let mut seen = Vec::new();
        for id in ThemeId::ALL {
            let Some(accent) = id.accent() else { continue };
            for accent in ACCENTS.into_iter().chain([accent]) {
                let t = Theme::new(id, accent);
                let empty = over(t.background, (0, 0.0));
                for (below, letter, legend) in [(over(t.key, t.background), 7.0, 4.0), (over(t.special, t.background), 7.0, 4.0), (empty, 7.0, 4.5)] {
                    assert!(contrast(t.letter, below) >= letter, "{id:?}: letters on {below:06X}: {:.1}", contrast(t.letter, below));
                    assert!(contrast(t.legend, below) >= legend, "{id:?}: small labels on {below:06X}: {:.1}", contrast(t.legend, below));
                }
                assert!(contrast(t.on_accent, t.accent) >= 2.7, "{id:?}: text on {accent:06X}");
                assert!(contrast(t.accent_text, over(t.special, t.background)) >= 4.5, "{id:?}: {accent:06X} as text");
            }
            let t = Theme::new(id, accent);
            assert!(!seen.contains(&(t.background.0, t.key.0)), "{id:?}");
            seen.push((t.background.0, t.key.0));
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn what_is_switched_on_can_be_read() {
        for id in ThemeId::ALL {
            for accent in ACCENTS.into_iter().chain(id.accent()) {
                let t = Theme::new(id, accent);
                for fill in [t.active(), t.accent_ink(), t.pressed(t.key, 1.0)] {
                    let got = contrast(t.on(fill), over(fill, t.background));
                    assert!(got >= 2.4, "{id:?}/{accent:06X}: {got:.1} on {fill:x?}");
                }
            }
        }
    }

    #[test]
    fn glass_and_clear_have_nothing_behind_their_keys_unless_asked() {
        for id in ThemeId::ALL {
            let plain = Theme::new(id, ACCENTS[0]);
            let [nothing, blur, tint] = Behind::ALL.map(|b| plain.backed(id, b));
            assert_eq!(nothing.recipe(), plain.recipe());
            if !matches!(id, ThemeId::Glass | ThemeId::Clear) {
                assert_eq!((blur.recipe(), tint.recipe()), (plain.recipe(), plain.recipe()), "{id:?}");
                continue;
            }
            assert_eq!((plain.style, plain.background.1), (Style::Clear, 0.0), "{id:?}");
            assert_eq!((blur.style, blur.background.1), (Style::Frosted, 0.0), "{id:?}");
            assert!(tint.background.1 > 0.0, "{id:?}");
            for t in [nothing, blur, tint] {
                assert_eq!((t.key, t.special), (plain.key, plain.special), "only what is behind them changes");
                assert_eq!(Theme::of(&t.recipe()).text_shadow, t.text_shadow);
                for fill in [t.active(), t.accent_ink(), t.pressed(t.key, 1.0)] {
                    assert!(contrast(t.on(fill), over(fill, t.background)) >= 2.4, "{id:?} on {fill:x?}");
                }
            }
        }
    }

    #[test]
    fn colours_survive_the_sliders() {
        for hex in [0x000000, 0xFFFFFF, 0x17181C, 0x4C8DFF, 0xE97B2E, 0x14A899, 0xFF0000, 0x808080] {
            let (h, s, v) = to_hsv(hex);
            assert_eq!(from_hsv(h, s, v), hex, "{hex:06X}");
        }
    }

    #[test]
    fn themes_survive_their_file() {
        let folder = std::env::temp_dir().join(format!("bramble-themes-{}", std::process::id()));
        for id in ThemeId::ALL {
            let recipe = Theme::new(id, ACCENTS[3]).recipe();
            assert_eq!(Recipe::parse(&recipe.format()), recipe, "{id:?}");
            if id.accent().is_none() {
                OwnTheme { name: OwnTheme::free_name(id.name(), &[]), recipe }.save(&folder).unwrap();
            }
        }
        let all = OwnTheme::load_all(&folder);
        assert_eq!(all.iter().map(|t| &t.name[..]).collect::<Vec<_>>(), ["My BlackBerry", "My Clear", "My Glass", "My Light", "My Modern"]);
        assert_eq!(OwnTheme::free_name("Glass", &all), "My Glass 2");
        assert_eq!(OwnTheme::free_name("My Glass 2", &all), "My Glass 2");
        OwnTheme::delete(&folder, "My Glass");
        assert_eq!(OwnTheme::load_all(&folder).len(), 4);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_half_written_theme_file_still_works() {
        let r = Recipe::parse("letters = blue\nletter_keys = #112233 40%\nedge = 500%\naccent=ff8800\nstyle = see-through");
        assert_eq!((r.key, r.edge, r.accent, r.style), ((0x112233, 0.4), 1.0, 0xFF8800, Style::Clear));
        assert_eq!(r.letter, 0xFFFFFF);
    }

    #[test]
    fn own_themes_look_like_what_they_were_made_from() {
        for id in ThemeId::ALL {
            let from = Theme::new(id, ACCENTS[0]);
            let own = Theme::of(&from.recipe());
            assert_eq!((own.key, own.special, own.letter, own.style), (from.key, from.special, from.letter, from.style));
            assert!(contrast(own.accent_text, over(own.special, own.background)) >= 4.5, "{id:?}");
            assert_eq!(own.text_shadow, from.text_shadow);
        }
        let pale = Theme::of(&Recipe { accent: 0xFFF176, ..Theme::new(ThemeId::Modern, 0).recipe() });
        assert_ne!(pale.on_accent, 0xFFFFFF, "white on pale yellow cannot be read");
    }

    #[test]
    fn pressing_goes_from_rest_to_accent() {
        let t = Theme::new(ThemeId::Modern, ACCENTS[0]);
        assert_eq!(t.pressed(t.key, 0.0), t.key);
        assert_ne!(t.pressed(t.key, 1.0).0, t.key.0);
    }
}
