//! Every setting is a choice from a short list, so one table drives the settings screen,
//! the saved file and the defaults. Add a setting by adding an `Item` and a line in `SPECS`.

use crate::aim::Aim;
use crate::layout::Mode;
use crate::motion::Motion;
use crate::theme::{ACCENTS, ThemeId};
use crate::trackpad::Feel;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Look,
    Keys,
    Trackpad,
    General,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Look, Tab::Keys, Tab::Trackpad, Tab::General];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Look => "Appearance",
            Tab::Keys => "Keyboard",
            Tab::Trackpad => "Trackpad",
            Tab::General => "General",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Theme,
    Accent,
    Labels,
    Motion,
    Height,
    Spacing,
    FunctionRow,
    Suggest,
    Correct,
    Learn,
    Repeat,
    Trackpad,
    Place,
    PointerSpeed,
    Acceleration,
    TapClick,
    TapDrag,
    ScrollSpeed,
    ScrollDirection,
    Autostart,
    Replace,
    AutoShow,
}

pub struct Spec {
    pub item: Item,
    pub tab: Tab,
    /// Name in the settings file.
    key: &'static str,
    pub title: &'static str,
    pub options: &'static [&'static str],
    default: u8,
}

const fn spec(item: Item, tab: Tab, key: &'static str, title: &'static str, options: &'static [&'static str], default: u8) -> Spec {
    Spec { item, tab, key, title, options, default }
}

const OFF_ON: &[&str] = &["Off", "On"];

pub const SPECS: [Spec; 22] = [
    spec(Item::Theme, Tab::Look, "theme", "Theme", &["Modern", "Light", "Glass", "Clear", "BlackBerry"], 0),
    spec(Item::Accent, Tab::Look, "accent", "Accent color", &["Blue", "Teal", "Green", "Purple", "Pink", "Orange"], 0),
    spec(Item::Labels, Tab::Look, "labels", "Letters on keys", &["Automatic", "Capitals"], 0),
    spec(Item::Motion, Tab::Look, "animations", "Animations", &["Off", "Subtle", "Lively"], 2),
    spec(Item::Height, Tab::Keys, "height", "Keyboard height", &["Small", "Medium", "Large", "Extra"], 1),
    spec(Item::Spacing, Tab::Keys, "spacing", "Key spacing", &["Tight", "Normal", "Roomy"], 1),
    spec(Item::FunctionRow, Tab::Keys, "function_row", "F1 to F12 row", OFF_ON, 0),
    spec(Item::Suggest, Tab::Keys, "suggestions", "Suggest words", OFF_ON, 1),
    spec(Item::Correct, Tab::Keys, "fix_typos", "Fix typos", OFF_ON, 1),
    spec(Item::Learn, Tab::Keys, "learn", "Learn my typing", OFF_ON, 1),
    spec(Item::Repeat, Tab::Keys, "repeat_delay", "Hold to repeat after", &["Short", "Medium", "Long"], 1),
    spec(Item::Trackpad, Tab::Trackpad, "trackpad", "Show trackpad", OFF_ON, 1),
    spec(Item::Place, Tab::Trackpad, "trackpad_place", "Position", &["Right", "Left", "Below"], 0),
    spec(Item::PointerSpeed, Tab::Trackpad, "pointer_speed", "Pointer speed", &["1", "2", "3", "4", "5", "6", "7"], 2),
    spec(Item::Acceleration, Tab::Trackpad, "acceleration", "Speed up fast swipes", OFF_ON, 1),
    spec(Item::TapClick, Tab::Trackpad, "tap_to_click", "Tap to click", OFF_ON, 1),
    spec(Item::TapDrag, Tab::Trackpad, "tap_and_drag", "Tap, then drag", OFF_ON, 1),
    spec(Item::ScrollSpeed, Tab::Trackpad, "scroll_speed", "Scroll speed", &["Slow", "Medium", "Fast"], 1),
    spec(Item::ScrollDirection, Tab::Trackpad, "scroll_direction", "Scroll direction", &["Natural", "Reversed"], 0),
    spec(Item::Autostart, Tab::General, "start_with_windows", "Start with Windows", OFF_ON, 1),
    spec(Item::Replace, Tab::General, "replace_windows_keyboard", "Replace Windows keyboard", OFF_ON, 1),
    spec(Item::AutoShow, Tab::General, "open_on_tap", "Open when I tap a text box", OFF_ON, 1),
];

impl Item {
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Right,
    Left,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Use `get` and `set`.
    pub choices: [u8; SPECS.len()],
    pub mode: Mode,
    /// Top-left corner of the mini keyboard on screen, in pixels.
    pub mini_at: Option<(i32, i32)>,
    /// Size of the mini keyboard without its trackpad, in 96-DPI units.
    pub mini_size: Option<(i32, i32)>,
    /// How far this person's taps miss.
    pub aim: Aim,
    /// The first run put Bramble in place; later choices are not overridden.
    pub installed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            choices: std::array::from_fn(|i| SPECS[i].default),
            mode: Mode::Full,
            mini_at: None,
            mini_size: None,
            aim: Aim::default(),
            installed: false,
        }
    }
}

impl Settings {
    pub fn get(&self, item: Item) -> usize {
        self.choices[item as usize] as usize
    }

    pub fn set(&mut self, item: Item, choice: usize) {
        self.choices[item as usize] = choice.min(item.spec().options.len() - 1) as u8;
    }

    pub fn with(mut self, item: Item, choice: usize) -> Self {
        self.set(item, choice);
        self
    }

    pub fn on(&self, item: Item) -> bool {
        self.get(item) == 1
    }

    pub fn theme(&self) -> ThemeId {
        ThemeId::ALL[self.get(Item::Theme)]
    }

    pub fn accent(&self) -> u32 {
        ACCENTS[self.get(Item::Accent)]
    }

    pub fn motion(&self) -> Motion {
        [Motion::Off, Motion::Subtle, Motion::Lively][self.get(Item::Motion)]
    }

    pub fn place(&self) -> Place {
        [Place::Right, Place::Left, Place::Below][self.get(Item::Place)]
    }

    /// Height of one row of keys in 96-DPI units, spacing included.
    pub fn row_height(&self) -> f32 {
        [60.0, 70.0, 80.0, 92.0][self.get(Item::Height)]
    }

    /// Space between keys in 96-DPI units.
    pub fn gap(&self) -> f32 {
        [4.0, 7.0, 10.0][self.get(Item::Spacing)]
    }

    pub fn feel(&self) -> Feel {
        Feel {
            speed: [0.35, 0.5, 0.75, 1.0, 1.3, 1.65, 2.1][self.get(Item::PointerSpeed)],
            accelerate: self.on(Item::Acceleration),
            tap_click: self.on(Item::TapClick),
            tap_drag: self.on(Item::TapDrag),
            scroll: [0.55, 1.0, 1.7][self.get(Item::ScrollSpeed)],
            scroll_reversed: self.get(Item::ScrollDirection) == 1,
        }
    }

    pub fn repeat_delay_ms(&self) -> u32 {
        [280, 420, 650][self.get(Item::Repeat)]
    }

    pub fn folder() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Bramble"))
    }

    fn path() -> Option<PathBuf> {
        Some(Self::folder()?.join("settings.txt"))
    }

    pub fn load() -> Self {
        Self::path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    /// Losing a setting is not worth interrupting anyone for, so errors are ignored.
    pub fn save(&self) {
        if let Some(p) = Self::path() {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, self.format());
        }
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let pair = |v: &str| {
            let (a, b) = v.split_once(',')?;
            Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?))
        };
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            let ints = || pair(value).map(|(a, b)| (a as i32, b as i32));
            match key {
                "mode" => {
                    s.mode = match value {
                        "split" => Mode::Split,
                        "mini" => Mode::Mini,
                        _ => Mode::Full,
                    }
                }
                "mini_at" => s.mini_at = ints(),
                "mini_size" => s.mini_size = ints(),
                "installed" => s.installed = value == "yes",
                "aim_left" => s.aim.hands[0] = pair(value).unwrap_or_default(),
                "aim_right" => s.aim.hands[1] = pair(value).unwrap_or_default(),
                "aim_letters" => {
                    for (to, from) in s.aim.letters.iter_mut().zip(value.split_whitespace()) {
                        *to = pair(from).unwrap_or_default();
                    }
                }
                _ => {
                    if let Some(spec) = SPECS.iter().find(|x| x.key == key)
                        && let Some(i) = spec.options.iter().position(|o| o.eq_ignore_ascii_case(value))
                    {
                        s.set(spec.item, i);
                    }
                }
            }
        }
        s
    }

    fn format(&self) -> String {
        let mode = match self.mode {
            Mode::Full => "full",
            Mode::Split => "split",
            Mode::Mini => "mini",
        };
        let mut out = format!("mode={mode}\n");
        for spec in &SPECS {
            out += &format!("{}={}\n", spec.key, spec.options[self.get(spec.item)].to_lowercase());
        }
        for (key, value) in [("mini_at", self.mini_at), ("mini_size", self.mini_size)] {
            if let Some((a, b)) = value {
                out += &format!("{key}={a},{b}\n");
            }
        }
        if self.installed {
            out += "installed=yes\n";
        }
        for (key, (x, y)) in ["aim_left", "aim_right"].into_iter().zip(self.aim.hands) {
            out += &format!("{key}={x:.3},{y:.3}\n");
        }
        let letters: Vec<_> = self.aim.letters.iter().map(|(x, y)| format!("{x:.3},{y:.3}")).collect();
        out += &format!("aim_letters={}\n", letters.join(" "));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_are_in_item_order() {
        for (i, spec) in SPECS.iter().enumerate() {
            assert_eq!(spec.item as usize, i, "{}", spec.title);
            assert!((spec.default as usize) < spec.options.len());
        }
        assert_eq!(Item::Theme.spec().options, ThemeId::ALL.map(|t| t.name()));
        assert_eq!(Item::Accent.spec().options.len(), ACCENTS.len());
    }

    #[test]
    fn survives_a_round_trip() {
        let mut s = Settings { mode: Mode::Mini, mini_at: Some((-5, 300)), mini_size: Some((500, 280)), ..Default::default() };
        s.aim.hands = [(0.125, -0.05), (0.25, 0.0)];
        s.aim.letters[25] = (-0.1, 0.05);
        s.installed = true;
        for spec in &SPECS {
            s.set(spec.item, spec.options.len() - 1);
        }
        assert_eq!(Settings::parse(&s.format()), s);
    }

    #[test]
    fn garbage_and_old_files_fall_back_to_defaults() {
        assert_eq!(Settings::parse("mode=banana\nmini_at=x\ntheme=neon\nwhat"), Settings::default());
        assert_eq!(Settings::parse("mode=full\ntrackpad=off\ntheme=glass").theme(), ThemeId::Glass);
    }
}
