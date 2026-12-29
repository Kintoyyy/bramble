//! Every setting is a choice from a short list or a number on a slider, so one table drives the
//! settings screen, the saved file and the defaults. Add a setting by adding an `Item` and a
//! line in `SPECS`.

use crate::aim::Aim;
use crate::apps::Group;
use crate::bar::Bar;
use crate::gestures::{Does, Gesture, Gestures};
use crate::layout::{Mode, Playing};
use crate::motion::Motion;
use crate::theme::{ACCENTS, Behind, OwnTheme, Theme, ThemeId};
use crate::trackpad::{Feel, Swipe};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Themes,
    Look,
    Keys,
    Typing,
    Trackpad,
    Clipboard,
    Apps,
    General,
    About,
}

impl Tab {
    pub const ALL: [Tab; 9] =
        [Tab::Themes, Tab::Look, Tab::Keys, Tab::Typing, Tab::Trackpad, Tab::Clipboard, Tab::Apps, Tab::General, Tab::About];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Themes => "Themes",
            Tab::Look => "Look",
            Tab::Keys => "Keyboard",
            Tab::Typing => "Typing",
            Tab::Trackpad => "Trackpad",
            Tab::Clipboard => "Clipboard",
            Tab::Apps => "Apps",
            Tab::General => "General",
            Tab::About => "About",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Theme,
    Behind,
    Accent,
    Labels,
    LetterSize,
    Roundness,
    Motion,
    Height,
    Spacing,
    FunctionRow,
    ThumbReach,
    Lift,
    Hold,
    Repeat,
    RepeatRate,
    Media,
    Suggest,
    Correct,
    Learn,
    Trackpad,
    PadAway,
    Place,
    PadSize,
    Wheel,
    PointerSpeed,
    Acceleration,
    PointerHide,
    TapClick,
    TapDrag,
    ScrollSpeed,
    Momentum,
    ScrollDirection,
    Swipe,
    Clips,
    ClipImages,
    ClipCount,
    ClipClose,
    TerminalRow,
    TerminalPad,
    TerminalBar,
    RemoteRow,
    RemotePad,
    RemoteBar,
    BrowserRow,
    BrowserPad,
    BrowserBar,
    Autostart,
    Replace,
    AutoShow,
    /// Only if it opened by itself.
    AutoHide,
    Pill,
}

pub enum Kind {
    Choice(&'static [&'static str]),
    /// A slider from `min` to `max`.
    Range { min: i16, max: i16, step: i16, unit: &'static str },
}

pub struct Spec {
    pub item: Item,
    pub tab: Tab,
    /// Name in the settings file.
    key: &'static str,
    pub title: &'static str,
    pub kind: Kind,
    default: i16,
}

const fn spec(item: Item, tab: Tab, key: &'static str, title: &'static str, options: &'static [&'static str], default: i16) -> Spec {
    Spec { item, tab, key, title, kind: Kind::Choice(options), default }
}

const fn range(item: Item, tab: Tab, key: &'static str, title: &'static str, (min, max, step): (i16, i16, i16), unit: &'static str, default: i16) -> Spec {
    Spec { item, tab, key, title, kind: Kind::Range { min, max, step, unit }, default }
}

const OFF_ON: &[&str] = &["Off", "On"];
/// For some programs only.
const USUAL: &[&str] = &["As usual", "Off", "On"];
const WHICH_BAR: &[&str] = &["As usual", "Its own"];

pub const SPECS: [Spec; 51] = [
    spec(Item::Theme, Tab::Themes, "theme", "Theme", &ThemeId::NAMES, 0),
    spec(Item::Behind, Tab::Themes, "glass_background", "Glass and Clear background", &["None", "Blurred", "Tinted"], 0),
    spec(Item::Accent, Tab::Look, "accent", "Accent color", &["Blue", "Teal", "Green", "Purple", "Pink", "Orange"], 0),
    spec(Item::Labels, Tab::Look, "labels", "Letters on keys", &["Automatic", "Capitals"], 0),
    range(Item::LetterSize, Tab::Look, "letter_size", "Letter size", (70, 140, 5), "%", 100),
    range(Item::Roundness, Tab::Look, "roundness", "Rounded corners", (0, 100, 5), "%", 45),
    spec(Item::Motion, Tab::Look, "animations", "Animations", &["Off", "Subtle", "Lively"], 2),
    range(Item::Height, Tab::Keys, "height", "Keyboard height", (70, 160, 2), "%", 100),
    range(Item::Spacing, Tab::Keys, "spacing", "Key spacing", (1, 16, 1), "", 7),
    spec(Item::FunctionRow, Tab::Keys, "function_row", "F1 to F12 row", OFF_ON, 0),
    range(Item::ThumbReach, Tab::Keys, "thumb_reach", "Split: thumb reach", (82, 130, 1), "%", 100),
    range(Item::Lift, Tab::Keys, "split_lift", "Split: raise the keys", (0, 120, 5), "", 0),
    spec(Item::Hold, Tab::Keys, "hold_for_others", "Hold for other characters", OFF_ON, 1),
    range(Item::Repeat, Tab::Keys, "repeat_delay", "Hold a key for", (150, 900, 10), " ms", 420),
    range(Item::RepeatRate, Tab::Keys, "repeat_rate", "Repeat speed", (8, 60, 1), "/s", 30),
    spec(Item::Media, Tab::Keys, "media_buttons", "Media buttons while playing", OFF_ON, 1),
    spec(Item::Suggest, Tab::Typing, "suggestions", "Suggest words", OFF_ON, 1),
    spec(Item::Correct, Tab::Typing, "fix_typos", "Fix typos", &["Off", "Careful", "Normal", "Eager"], 2),
    spec(Item::Learn, Tab::Typing, "learn", "Learn my typing", OFF_ON, 1),
    spec(Item::Trackpad, Tab::Trackpad, "trackpad", "Show trackpad", OFF_ON, 1),
    spec(Item::PadAway, Tab::Trackpad, "hide_trackpad_in_text", "Hide in text boxes", OFF_ON, 0),
    spec(Item::Place, Tab::Trackpad, "trackpad_place", "Position", &["Right", "Left", "Below"], 0),
    range(Item::PadSize, Tab::Trackpad, "trackpad_size", "Size", (60, 160, 5), "%", 100),
    spec(Item::Wheel, Tab::Trackpad, "scroll_strip", "Scroll strip beside it", &["Off", "Left", "Right"], 2),
    range(Item::PointerSpeed, Tab::Trackpad, "pointer_speed", "Pointer speed", (10, 300, 5), "%", 75),
    range(Item::Acceleration, Tab::Trackpad, "acceleration", "Speed up fast swipes", (0, 200, 10), "%", 100),
    range(Item::PointerHide, Tab::Trackpad, "hide_pointer", "Hide pointer after", (0, 15, 1), " s", 3),
    spec(Item::TapClick, Tab::Trackpad, "tap_to_click", "Tap to click", OFF_ON, 1),
    spec(Item::TapDrag, Tab::Trackpad, "tap_and_drag", "Tap, then drag", OFF_ON, 1),
    range(Item::ScrollSpeed, Tab::Trackpad, "scroll_speed", "Scroll speed", (20, 300, 5), "%", 100),
    range(Item::Momentum, Tab::Trackpad, "scroll_momentum", "Flicks roll on", (0, 200, 10), "%", 100),
    spec(Item::ScrollDirection, Tab::Trackpad, "scroll_direction", "Scroll direction", &["Natural", "Reversed"], 0),
    spec(Item::Swipe, Tab::Trackpad, "two_finger_swipe", "Two fingers sideways", &["Scroll", "Left = back", "Right = back"], 1),
    spec(Item::Clips, Tab::Clipboard, "clipboard", "Remember what I copy", OFF_ON, 1),
    spec(Item::ClipImages, Tab::Clipboard, "clipboard_pictures", "Pictures too", OFF_ON, 1),
    range(Item::ClipCount, Tab::Clipboard, "clipboard_size", "How many to keep", (10, 200, 10), "", 50),
    spec(Item::ClipClose, Tab::Clipboard, "clipboard_close", "Close after pasting", OFF_ON, 1),
    spec(Item::TerminalRow, Tab::Apps, "terminal_function_row", "Terminals: F1 to F12", USUAL, 2),
    spec(Item::TerminalPad, Tab::Apps, "terminal_trackpad", "Terminals: trackpad", USUAL, 0),
    spec(Item::TerminalBar, Tab::Apps, "terminal_bar", "Terminals: action bar", WHICH_BAR, 1),
    spec(Item::RemoteRow, Tab::Apps, "remote_function_row", "Remote: F1 to F12", USUAL, 0),
    spec(Item::RemotePad, Tab::Apps, "remote_trackpad", "Remote: trackpad", USUAL, 2),
    spec(Item::RemoteBar, Tab::Apps, "remote_bar", "Remote: action bar", WHICH_BAR, 1),
    spec(Item::BrowserRow, Tab::Apps, "browser_function_row", "Browsers: F1 to F12", USUAL, 0),
    spec(Item::BrowserPad, Tab::Apps, "browser_trackpad", "Browsers: trackpad", USUAL, 2),
    spec(Item::BrowserBar, Tab::Apps, "browser_bar", "Browsers: action bar", WHICH_BAR, 1),
    spec(Item::Autostart, Tab::General, "start_with_windows", "Start with Windows", OFF_ON, 1),
    spec(Item::Replace, Tab::General, "replace_windows_keyboard", "Replace Windows keyboard", OFF_ON, 1),
    spec(Item::AutoShow, Tab::General, "open_on_tap", "Open when I tap a text box", OFF_ON, 1),
    spec(Item::AutoHide, Tab::General, "close_by_itself", "Close when I tap elsewhere", OFF_ON, 1),
    spec(Item::Pill, Tab::General, "round_button", "Floating button while hidden", OFF_ON, 1),
];

/// What the words of version 0.2 stand for, now that these are sliders.
const BEFORE: &[(Item, &[(&str, i16)])] = &[
    (Item::Height, &[("small", 86), ("medium", 100), ("large", 114), ("extra", 131)]),
    (Item::Spacing, &[("tight", 4), ("normal", 7), ("roomy", 10)]),
    (Item::Repeat, &[("short", 280), ("medium", 420), ("long", 650)]),
    (Item::PointerSpeed, &[("1", 35), ("2", 50), ("3", 75), ("4", 100), ("5", 130), ("6", 165), ("7", 210)]),
    (Item::Acceleration, &[("off", 0), ("on", 100)]),
    (Item::ScrollSpeed, &[("slow", 55), ("medium", 100), ("fast", 170)]),
    (Item::Correct, &[("on", 2)]),
];

impl Item {
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }

    /// Changing it moves keys around.
    pub fn moves_things(self) -> bool {
        use Item::*;
        matches!(self, Height | Spacing | FunctionRow | ThumbReach | Lift | Media | Trackpad | PadAway | Place | PadSize | Wheel)
    }
}

impl Spec {
    /// Empty for sliders.
    pub fn options(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Choice(options) => options,
            Kind::Range { .. } => &[],
        }
    }

    fn fit(&self, value: i32) -> i16 {
        match self.kind {
            Kind::Choice(options) => value.clamp(0, options.len() as i32 - 1) as i16,
            Kind::Range { min, max, step, .. } => {
                let steps = ((value - min as i32) as f32 / step as f32).round() as i32;
                (min as i32 + steps * step as i32).clamp(min as i32, max as i32) as i16
            }
        }
    }

    /// Where a value is on the slider, 0 to 1.
    pub fn part(&self, value: i32) -> f32 {
        match self.kind {
            Kind::Range { min, max, .. } => (value - min as i32) as f32 / (max - min) as f32,
            _ => 0.0,
        }
    }

    pub fn at_part(&self, part: f32) -> i32 {
        match self.kind {
            Kind::Range { min, max, .. } => self.fit((min as f32 + (max - min) as f32 * part.clamp(0.0, 1.0)).round() as i32) as i32,
            _ => 0,
        }
    }

    /// The value one step up or down.
    pub fn nudged(&self, value: i32, up: bool) -> i32 {
        match self.kind {
            Kind::Range { step, .. } => self.fit(value + if up { step as i32 } else { -(step as i32) }) as i32,
            _ => value,
        }
    }

    pub fn show(&self, value: i32) -> String {
        match self.kind {
            Kind::Choice(options) => options[value as usize].into(),
            Kind::Range { .. } if self.item == Item::PointerHide && value == 0 => "Never".into(),
            Kind::Range { unit, .. } => format!("{value}{unit}"),
        }
    }

    fn read(&self, text: &str) -> Option<i16> {
        let text = text.to_lowercase();
        let before = BEFORE.iter().filter(|(i, _)| *i == self.item).flat_map(|(_, words)| words.iter());
        if let Some((_, value)) = before.into_iter().find(|(word, _)| *word == text) {
            return Some(*value);
        }
        match self.kind {
            Kind::Choice(options) => options.iter().position(|o| o.eq_ignore_ascii_case(&text)).map(|i| i as i16),
            Kind::Range { .. } => text.parse().ok().map(|v| self.fit(v)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Right,
    Left,
    Below,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// In the order of `SPECS`; see `value` and `set`.
    pub values: [i16; SPECS.len()],
    pub mode: Mode,
    /// Name of the theme in use, if it is one of the user's own.
    pub own_theme: Option<String>,
    /// Themes with an accent of their own use it until another one is picked for them.
    pub theme_accent: bool,
    /// The buttons on the action bar.
    pub bar: Bar,
    /// The same for the programs of `Group::SPECIAL`, if they have one of their own.
    pub bars: [Bar; 3],
    /// What the shortcuts on the trackpad do.
    pub gestures: Gestures,
    /// Only for the moment and never saved: whether the bar has buttons for media.
    pub media: Playing,
    /// The same: the clipboard or the command keys are open where the trackpad is.
    pub clips: bool,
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
            values: std::array::from_fn(|i| SPECS[i].default),
            mode: Mode::Full,
            own_theme: None,
            theme_accent: true,
            bar: Bar::default(),
            bars: Group::SPECIAL.map(Group::bar),
            gestures: Gestures::default(),
            media: Playing::Nothing,
            clips: false,
            mini_at: None,
            mini_size: None,
            aim: Aim::default(),
            installed: false,
        }
    }
}

impl Settings {
    /// The number on a slider, or which of the options is chosen.
    pub fn value(&self, item: Item) -> i32 {
        self.values[item as usize] as i32
    }

    pub fn get(&self, item: Item) -> usize {
        self.value(item) as usize
    }

    pub fn set(&mut self, item: Item, value: i32) {
        self.values[item as usize] = item.spec().fit(value);
    }

    pub fn with(mut self, item: Item, value: i32) -> Self {
        self.set(item, value);
        self
    }

    /// For settings that are off or on, or off or some kind of on.
    pub fn on(&self, item: Item) -> bool {
        self.value(item) != 0
    }

    /// The action bar for these programs, whether it is in use or not.
    pub fn bar_of(&self, group: Group) -> &Bar {
        Group::SPECIAL.iter().position(|g| *g == group).map_or(&self.bar, |i| &self.bars[i])
    }

    pub fn bar_mut(&mut self, group: Group) -> &mut Bar {
        match Group::SPECIAL.iter().position(|g| *g == group) {
            Some(i) => &mut self.bars[i],
            None => &mut self.bar,
        }
    }

    /// Whether the trackpad is on in these programs, if they have a say in it.
    pub fn pad_for(&self, group: Group) -> Option<bool> {
        let [_, pad, _] = group.items()?;
        self.on(pad).then(|| self.value(pad) == 2)
    }

    /// The settings as they are in these programs.
    pub fn suited(&self, group: Group) -> Settings {
        let mut s = self.clone();
        let Some([row, _, bar]) = group.items() else { return s };
        if self.on(row) {
            s.set(Item::FunctionRow, (self.value(row) == 2) as i32);
        }
        if self.on(bar) {
            s.bar = self.bar_of(group).clone();
        }
        let pad = self.pad_for(group).unwrap_or(self.on(Item::Trackpad));
        s.with(Item::Trackpad, pad as i32)
    }

    fn part(&self, item: Item) -> f32 {
        self.value(item) as f32 / 100.0
    }

    /// The theme in use. `own` are the user's own ones.
    pub fn theme(&self, own: &[OwnTheme]) -> Theme {
        let mine = self.own_theme.as_ref().and_then(|name| own.iter().find(|t| t.name == *name));
        match mine {
            Some(t) => Theme::of(&t.recipe),
            None => self.built_in(self.theme_id()),
        }
    }

    /// A built-in theme as it looks with these settings.
    pub fn built_in(&self, id: ThemeId) -> Theme {
        Theme::new(id, self.accent(id)).backed(id, Behind::ALL[self.get(Item::Behind)])
    }

    /// The accent a built-in theme has, or would have if it were chosen.
    pub fn accent(&self, id: ThemeId) -> u32 {
        match id.accent() {
            Some(accent) if self.theme_accent || id != self.theme_id() => accent,
            _ => ACCENTS[self.get(Item::Accent)],
        }
    }

    pub fn theme_id(&self) -> ThemeId {
        ThemeId::ALL[self.get(Item::Theme)]
    }

    pub fn letter_size(&self) -> f32 {
        self.part(Item::LetterSize)
    }

    /// 0 for square corners, 1 for as round as they get.
    pub fn roundness(&self) -> f32 {
        self.part(Item::Roundness)
    }

    pub fn motion(&self) -> Motion {
        [Motion::Off, Motion::Subtle, Motion::Lively][self.get(Item::Motion)]
    }

    pub fn place(&self) -> Place {
        [Place::Right, Place::Left, Place::Below][self.get(Item::Place)]
    }

    /// Where the strip for scrolling with one thumb is.
    pub fn wheel_side(&self) -> Option<Side> {
        [None, Some(Side::Left), Some(Side::Right)][self.get(Item::Wheel)]
    }

    /// Height of one row of keys in 96-DPI units, spacing included.
    pub fn row_height(&self) -> f32 {
        70.0 * self.part(Item::Height)
    }

    /// Space between keys in 96-DPI units.
    pub fn gap(&self) -> f32 {
        self.value(Item::Spacing) as f32
    }

    /// Empty space under the split keyboard, in 96-DPI units.
    pub fn lift(&self) -> f32 {
        if self.mode == Mode::Split { self.value(Item::Lift) as f32 } else { 0.0 }
    }

    pub fn thumb_reach(&self) -> f32 {
        self.part(Item::ThumbReach)
    }

    pub fn pad_size(&self) -> f32 {
        self.part(Item::PadSize)
    }

    pub fn feel(&self) -> Feel {
        Feel {
            speed: self.part(Item::PointerSpeed),
            accelerate: self.part(Item::Acceleration),
            tap_click: self.on(Item::TapClick),
            tap_drag: self.on(Item::TapDrag),
            scroll: self.part(Item::ScrollSpeed),
            momentum: self.part(Item::Momentum),
            scroll_reversed: self.on(Item::ScrollDirection),
            swipe: [Swipe::Scroll, Swipe::LeftIsBack, Swipe::RightIsBack][self.get(Item::Swipe)],
            corners: self.gestures.corners(),
        }
    }

    /// How sure a correction has to be; 1 is normal, more is more careful.
    pub fn caution(&self) -> f32 {
        [1.0, 1.6, 1.0, 0.65][self.get(Item::Correct)]
    }

    pub fn repeat_delay_ms(&self) -> u32 {
        self.value(Item::Repeat) as u32
    }

    pub fn repeat_every_ms(&self) -> u32 {
        1000 / self.value(Item::RepeatRate) as u32
    }

    /// How long the pointer stays after the trackpad was last used; None is for good.
    pub fn pointer_stays_ms(&self) -> Option<u32> {
        Some(self.value(Item::PointerHide) as u32 * 1000).filter(|ms| *ms > 0)
    }

    pub fn folder() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Bramble"))
    }

    /// The user's own themes, one text file each.
    pub fn themes_folder() -> Option<PathBuf> {
        Some(Self::folder()?.join("themes"))
    }

    /// Pinned clips; nothing else from the clipboard is ever written to disk.
    pub fn clips_folder() -> Option<PathBuf> {
        Some(Self::folder()?.join("clips"))
    }

    /// The commands behind the command keys.
    pub fn commands_file() -> Option<PathBuf> {
        Some(Self::folder()?.join("commands.txt"))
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
                "own_theme" => s.own_theme = Some(value.to_string()),
                "accent_from_theme" => s.theme_accent = value != "no",
                _ if key.starts_with("bar_") => {
                    for g in Group::ALL {
                        match key.strip_suffix(g.suffix()) {
                            Some("bar_left") => s.bar_mut(g).left = Bar::read(value),
                            Some("bar_right") => s.bar_mut(g).right = Bar::read(value),
                            _ => {}
                        }
                    }
                }
                _ if key.starts_with("gesture_") => {
                    if let (Some(g), Some(does)) = (Gesture::ALL.into_iter().find(|g| g.key() == key), Does::read(value)) {
                        s.gestures.set(g, does);
                    }
                }
                _ => {
                    if let Some(spec) = SPECS.iter().find(|x| x.key == key)
                        && let Some(v) = spec.read(value)
                    {
                        s.set(spec.item, v as i32);
                    }
                }
            }
        }
        for g in Group::ALL {
            s.bar_mut(g).mend();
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
            let value = match spec.kind {
                Kind::Choice(options) => options[self.get(spec.item)].to_lowercase(),
                Kind::Range { .. } => self.value(spec.item).to_string(),
            };
            out += &format!("{}={value}\n", spec.key);
        }
        if let Some(name) = &self.own_theme {
            out += &format!("own_theme={name}\n");
        }
        if !self.theme_accent {
            out += "accent_from_theme=no\n";
        }
        for g in Group::ALL.into_iter().filter(|g| *self.bar_of(*g) != g.bar()) {
            let (bar, name) = (self.bar_of(g), g.suffix());
            out += &format!("bar_left{name}={}\nbar_right{name}={}\n", Bar::write(&bar.left), Bar::write(&bar.right));
        }
        for (gesture, does) in self.gestures.changed() {
            out += &format!("{}={}\n", gesture.key(), does.write());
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
            assert_eq!(spec.fit(spec.default as i32), spec.default, "{}", spec.title);
        }
        assert_eq!(Item::Theme.spec().options(), ThemeId::ALL.map(|t| t.name()));
        assert_eq!(Item::Accent.spec().options().len(), ACCENTS.len());
    }

    #[test]
    fn survives_a_round_trip() {
        let mut s = Settings { mode: Mode::Mini, mini_at: Some((-5, 300)), mini_size: Some((500, 280)), ..Default::default() };
        s.own_theme = Some("My Glass 2".into());
        s.bar.put(3, true, 0);
        s.bar_mut(Group::Remote).take(5);
        s.bar_mut(Group::Browser).put(7, false, 0);
        s.gestures.set(Gesture::Hold, Does::Nothing);
        s.gestures.set(Gesture::LeftCorner, Does::Tool(3));
        s.theme_accent = false;
        s.aim.hands = [(0.125, -0.05), (0.25, 0.0)];
        s.aim.letters[25] = (-0.1, 0.05);
        s.installed = true;
        for spec in &SPECS {
            s.set(spec.item, 999);
        }
        assert_eq!(Settings::parse(&s.format()), s);
        assert_eq!(Settings::parse(&Settings::default().format()), Settings::default());
    }

    #[test]
    fn palettes_bring_their_own_accent_until_another_is_picked() {
        let teal = Settings::default().with(Item::Accent, 1);
        let gold = ThemeId::Midnight.accent().unwrap();
        let mut s = teal.clone().with(Item::Theme, ThemeId::Midnight as i32);
        assert_eq!((s.theme(&[]).accent, s.accent(ThemeId::Modern)), (gold, ACCENTS[1]));
        s.theme_accent = false;
        assert_eq!(s.theme(&[]).accent, ACCENTS[1]);
        assert_ne!(s.accent(ThemeId::Sakura), ACCENTS[1], "the others keep theirs");
        assert_eq!(teal.theme(&[]).accent, ACCENTS[1]);
    }

    #[test]
    fn garbage_falls_back_to_defaults() {
        assert_eq!(Settings::parse("mode=banana\nmini_at=x\ntheme=neon\nheight=tall\nwhat"), Settings::default());
    }

    #[test]
    fn settings_from_version_0_2_keep_their_meaning() {
        let s = Settings::parse("theme=glass\nheight=large\nspacing=roomy\npointer_speed=4\nacceleration=off\nscroll_speed=fast\nrepeat_delay=long\nfix_typos=on\ntrackpad=off");
        assert_eq!(s.theme_id(), ThemeId::Glass);
        assert_eq!((s.row_height().round(), s.gap()), (80.0, 10.0));
        assert_eq!((s.feel().speed, s.feel().accelerate, s.feel().scroll), (1.0, 0.0, 1.7));
        assert_eq!((s.repeat_delay_ms(), s.caution(), s.on(Item::Trackpad)), (650, 1.0, false));
        assert!(!Settings::parse("fix_typos=off").on(Item::Correct));
    }

    #[test]
    fn glass_can_be_blurred_or_tinted() {
        let glass = |text: &str| Settings::parse(&format!("theme=glass\n{text}")).theme(&[]).background.1;
        assert_eq!((glass(""), glass("glass_background=blurred")), (0.0, 0.0));
        assert!(glass("glass_background=tinted") > 0.3);
        // A theme of one's own says itself what is behind it.
        let own = [OwnTheme { name: "My Glass".into(), recipe: Theme::new(ThemeId::Glass, ACCENTS[0]).recipe() }];
        let s = Settings { own_theme: Some("My Glass".into()), ..Settings::default() }.with(Item::Behind, 2);
        assert_eq!(s.theme(&own).background.1, 0.0);
    }

    #[test]
    fn programs_can_have_a_setup_of_their_own() {
        let s = Settings::default().with(Item::Trackpad, 0);
        assert_eq!(s.suited(Group::Other), s);
        let terminal = s.suited(Group::Terminal);
        assert!(terminal.on(Item::FunctionRow) && !terminal.on(Item::Trackpad));
        assert_eq!(terminal.bar, Group::Terminal.bar());
        let browser = s.suited(Group::Browser);
        assert!(!browser.on(Item::FunctionRow) && browser.on(Item::Trackpad));
        assert_eq!((s.pad_for(Group::Terminal), s.pad_for(Group::Browser), s.pad_for(Group::Other)), (None, Some(true), None));
        let mut usual = s.with(Item::FunctionRow, 1).with(Item::TerminalBar, 0).with(Item::TerminalRow, 1);
        usual.bar.put(20, true, 0);
        let terminal = usual.suited(Group::Terminal);
        assert_eq!((terminal.on(Item::FunctionRow), &terminal.bar), (false, &usual.bar));
    }

    #[test]
    fn sliders_land_on_their_steps() {
        let spec = Item::PointerSpeed.spec();
        for i in 0..=50 {
            let v = spec.at_part(i as f32 / 50.0);
            assert_eq!(v % 5, 0);
            assert_eq!(spec.at_part(spec.part(v)), v);
        }
        assert_eq!((spec.nudged(75, true), spec.nudged(75, false), spec.nudged(300, true)), (80, 70, 300));
        assert_eq!(Item::PointerHide.spec().show(0), "Never");
    }
}
