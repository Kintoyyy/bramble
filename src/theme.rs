//! Looks. `Style` picks how things are drawn; the rest is colour.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeId {
    #[default]
    Modern,
    Light,
    Glass,
    Clear,
    BlackBerry,
}

impl ThemeId {
    pub const ALL: [ThemeId; 5] = [ThemeId::Modern, ThemeId::Light, ThemeId::Glass, ThemeId::Clear, ThemeId::BlackBerry];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Modern => "Modern",
            ThemeId::Light => "Light",
            ThemeId::Glass => "Glass",
            ThemeId::Clear => "Clear",
            ThemeId::BlackBerry => "BlackBerry",
        }
    }
}

/// Same order as the "Accent color" setting.
pub const ACCENTS: [u32; 6] = [0x4C8DFF, 0x14A899, 0x35A85F, 0x8B6CF2, 0xE8558F, 0xE97B2E];

/// Colour and opacity.
pub type Ink = (u32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Flat,
    /// Blurred background with light-catching edges.
    Frosted,
    /// See straight through the window.
    Clear,
    /// Glossy caps and chrome.
    Sculpted,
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

fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    (mix(a.0, b.0, t), a.1 + (b.1 - a.1) * t)
}

impl Theme {
    pub fn new(id: ThemeId, accent: u32) -> Self {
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
                style: Style::Frosted,
                background: (0x0D1220, 0.42),
                key: (0xFFFFFF, 0.20),
                special: (0xFFFFFF, 0.10),
                rim: [(0xFFFFFF, 0.46), (0xFFFFFF, 0.06)],
                shadow: 0.0,
                legend: 0xD5DCE8,
                accent_text: mix(accent, 0xFFFFFF, 0.55),
                locked: 0xFF9085,
                text_shadow: 0.25,
                ..modern
            },
            ThemeId::Clear => Theme {
                style: Style::Clear,
                background: (0x05070C, 0.16),
                key: (0x10141C, 0.42),
                special: (0x10141C, 0.26),
                rim: [(0xFFFFFF, 0.50), (0xFFFFFF, 0.18)],
                shadow: 0.0,
                legend: 0xE2E7F0,
                accent_text: mix(accent, 0xFFFFFF, 0.55),
                locked: 0xFF9085,
                text_shadow: 0.7,
                ..modern
            },
            ThemeId::BlackBerry => Theme {
                style: Style::Sculpted,
                background: (0x050506, 1.0),
                letter: 0xF6F6F4,
                legend: 0xB9BEC6,
                locked: 0xFF3B30,
                ..modern
            },
        }
    }

    pub fn sculpted(&self) -> bool {
        self.style == Style::Sculpted
    }

    pub fn accent_ink(&self) -> Ink {
        let glassy = matches!(self.style, Style::Frosted | Style::Clear);
        (self.accent, if glassy { 0.72 } else { 1.0 })
    }

    /// A key that is `amount` pressed, starting from `rest`.
    pub fn pressed(&self, rest: Ink, amount: f32) -> Ink {
        blend(rest, (mix(self.accent, 0xFFFFFF, 0.12), 0.95), amount)
    }

    /// A modifier or Select that is on.
    pub fn active(&self) -> Ink {
        blend(self.special, self.accent_ink(), 0.55)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(hex: u32) -> f32 {
        let c = |s: u32| {
            let v = ((hex >> s) & 0xFF) as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
    }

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
    fn pressing_goes_from_rest_to_accent() {
        let t = Theme::new(ThemeId::Modern, ACCENTS[0]);
        assert_eq!(t.pressed(t.key, 0.0), t.key);
        assert_ne!(t.pressed(t.key, 1.0).0, t.key.0);
    }
}
