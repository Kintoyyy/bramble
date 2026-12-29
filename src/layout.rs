//! Key definitions and geometry. All coordinates are physical pixels.

use crate::aim::Aim;
use crate::bar::Bar;
use crate::clips::LEAST_W;
use crate::mods::Mod;
use crate::settings::{Item, Place, Settings, Side};

/// Windows virtual-key codes used by the layout.
pub mod vk {
    pub const BACK: u16 = 0x08;
    pub const TAB: u16 = 0x09;
    pub const RETURN: u16 = 0x0D;
    pub const SHIFT: u16 = 0x10;
    pub const CONTROL: u16 = 0x11;
    pub const MENU: u16 = 0x12;
    pub const PAUSE: u16 = 0x13;
    pub const CAPITAL: u16 = 0x14;
    pub const ESCAPE: u16 = 0x1B;
    pub const SPACE: u16 = 0x20;
    pub const PRIOR: u16 = 0x21;
    pub const NEXT: u16 = 0x22;
    pub const END: u16 = 0x23;
    pub const HOME: u16 = 0x24;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    pub const SNAPSHOT: u16 = 0x2C;
    pub const INSERT: u16 = 0x2D;
    pub const DELETE: u16 = 0x2E;
    pub const LWIN: u16 = 0x5B;
    pub const APPS: u16 = 0x5D;
    pub const F1: u16 = 0x70;
    pub const SCROLL: u16 = 0x91;
    pub const VOLUME_MUTE: u16 = 0xAD;
    pub const VOLUME_DOWN: u16 = 0xAE;
    pub const VOLUME_UP: u16 = 0xAF;
    pub const MEDIA_NEXT: u16 = 0xB0;
    pub const MEDIA_PREV: u16 = 0xB1;
    pub const MEDIA_PLAY: u16 = 0xB3;
    pub const OEM_1: u16 = 0xBA;
    pub const OEM_PLUS: u16 = 0xBB;
    pub const OEM_COMMA: u16 = 0xBC;
    pub const OEM_MINUS: u16 = 0xBD;
    pub const OEM_PERIOD: u16 = 0xBE;
    pub const OEM_2: u16 = 0xBF;
    pub const OEM_3: u16 = 0xC0;
    pub const OEM_4: u16 = 0xDB;
    pub const OEM_5: u16 = 0xDC;
    pub const OEM_6: u16 = 0xDD;
    pub const OEM_7: u16 = 0xDE;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Key(u16),
    /// Virtual keys pressed together, e.g. Ctrl+Insert.
    Chord(&'static [u16]),
    Mod(Mod),
    /// Toggles select mode: arrows and the trackpad extend a selection.
    Select,
    /// Buttons that control the keyboard itself.
    Control(Control),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Hide,
    Mode(Mode),
    Trackpad,
    Navigate,
    Clipboard,
    Commands,
    Settings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Docked across the bottom; the desktop shrinks to fit above it.
    #[default]
    Full,
    /// Docked, halves at the edges for thumbs, trackpad between them.
    Split,
    /// Small floating window that can be dragged and resized.
    Mini,
}

/// One key cap. Labels in U+E000..U+F8FF are drawn with Segoe Fluent Icons.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub label: &'static str,
    /// What an icon means, shown when it is pressed or under it on the navigation page.
    pub name: &'static str,
    /// Small upper legend: what Shift produces.
    pub shift: &'static str,
    /// Replaces the label while Fn is on.
    pub fn_label: &'static str,
    pub action: Action,
    /// What the key does while Fn is on, if anything different.
    pub fn_action: Option<Action>,
    /// Width relative to a letter key.
    pub units: f32,
}

const fn key(label: &'static str, shift: &'static str, vk: u16) -> Key {
    Key { label, name: "", shift, fn_label: "", action: Action::Key(vk), fn_action: None, units: 1.0 }
}
const fn wide(label: &'static str, vk: u16, units: f32) -> Key {
    Key { units, ..key(label, "", vk) }
}
const fn modifier(label: &'static str, m: Mod, units: f32) -> Key {
    Key { action: Action::Mod(m), units, ..key(label, "", 0) }
}
const fn icon(label: &'static str, name: &'static str, action: Action) -> Key {
    Key { name, action, ..key(label, "", 0) }
}
const fn chord(label: &'static str, name: &'static str, keys: &'static [u16]) -> Key {
    icon(label, name, Action::Chord(keys))
}
const fn control(label: &'static str, name: &'static str, c: Control) -> Key {
    icon(label, name, Action::Control(c))
}

impl Key {
    /// Adds what the key does while Fn is on.
    const fn func(self, fn_label: &'static str, vk: u16) -> Key {
        Key { fn_label, fn_action: Some(Action::Key(vk)), ..self }
    }
    const fn func_chord(self, fn_label: &'static str, keys: &'static [u16]) -> Key {
        Key { fn_label, fn_action: Some(Action::Chord(keys)), ..self }
    }

    /// The character this key types without Shift, for keys that type one.
    pub fn char(&self) -> Option<char> {
        let mut c = self.label.chars();
        match (self.action, c.next(), c.next()) {
            (Action::Key(_), Some(x), None) if x.is_ascii() => Some(x),
            _ => None,
        }
    }
}

pub const WIN_LOGO: &str = "win";
const CTRL: u16 = vk::CONTROL;
const SHIFT: u16 = vk::SHIFT;
const ALT: u16 = vk::MENU;
const WIN: u16 = vk::LWIN;
const fn c(letter: u8) -> u16 {
    letter as u16
}

// ---- action bar ----------------------------------------------------------

// Copy and Paste use the Insert chords because terminals understand them too, and unlike
// Ctrl+C they can never interrupt whatever runs on the server.
const SELECT: Key = icon("\u{E8AC}", "Select", Action::Select);
const COPY: Key = chord("\u{E8C8}", "Copy", &[CTRL, vk::INSERT]);
const PASTE: Key = chord("\u{E77F}", "Paste", &[SHIFT, vk::INSERT]);
const STOP: Key = chord("\u{E71A}", "Stop (Ctrl+C)", &[CTRL, c(b'C')]).func_chord("^D", &[CTRL, c(b'D')]);
const CLIPBOARD: Key = control("\u{F0E3}", "Clipboard", Control::Clipboard);
const NAVIGATE: Key = control("\u{E7C2}", "Navigate", Control::Navigate);
const TRACKPAD: Key = control("pad", "Trackpad", Control::Trackpad);
const SETTINGS: Key = control("\u{E713}", "Settings", Control::Settings);
const HIDE: Key = control("\u{E70D}", "Hide keyboard", Control::Hide);
const FULL: Key = control("full", "Full keyboard", Control::Mode(Mode::Full));
const SPLIT: Key = control("split", "Split keyboard", Control::Mode(Mode::Split));
const MINI: Key = control("mini", "Mini keyboard", Control::Mode(Mode::Mini));

const PREVIOUS: Key = icon("\u{E892}", "Previous", Action::Key(vk::MEDIA_PREV));
const PLAY: Key = icon("\u{E768}", "Play", Action::Key(vk::MEDIA_PLAY));
const PAUSE: Key = icon("\u{E769}", "Pause", Action::Key(vk::MEDIA_PLAY));
const NEXT: Key = icon("\u{E893}", "Next", Action::Key(vk::MEDIA_NEXT));
const QUIETER: Key = icon("\u{E993}", "Quieter", Action::Key(vk::VOLUME_DOWN));
const LOUDER: Key = icon("\u{E995}", "Louder", Action::Key(vk::VOLUME_UP));

/// Everything that can be on the action bar, with its name in the settings file. Which ones are
/// there to begin with is up to `Bar`.
pub const TOOLS: &[(&str, Key)] = &[
    ("select", SELECT),
    ("copy", COPY),
    ("paste", PASTE),
    ("clipboard", CLIPBOARD),
    ("screenshot", chord("\u{E722}", "Screenshot", &[WIN, SHIFT, c(b'S')])),
    ("cut", chord("\u{E8C6}", "Cut", &[CTRL, c(b'X')])),
    ("select_all", chord("\u{E8B3}", "Select all", &[CTRL, c(b'A')])),
    ("undo", chord("\u{E7A7}", "Undo", &[CTRL, c(b'Z')])),
    ("redo", chord("\u{E7A6}", "Redo", &[CTRL, c(b'Y')])),
    ("stop", STOP),
    ("emoji", chord("\u{E76E}", "Emoji", &[WIN, vk::OEM_PERIOD])),
    ("switch_app", chord("\u{E7C4}", "Switch app", &[ALT, vk::TAB])),
    ("navigate", NAVIGATE),
    ("full", FULL),
    ("split", SPLIT),
    ("mini", MINI),
    ("trackpad", TRACKPAD),
    ("settings", SETTINGS),
    ("hide", HIDE),
    ("esc", icon("Esc", "Escape", Action::Key(vk::ESCAPE))),
    ("tab", icon("Tab", "Tab key", Action::Key(vk::TAB))),
    ("find", chord("\u{E721}", "Find", &[CTRL, c(b'F')])),
    ("save", chord("\u{E74E}", "Save", &[CTRL, c(b'S')])),
    ("new_tab", chord("\u{E710}", "New tab", &[CTRL, c(b'T')])),
    ("reload", icon("\u{E72C}", "Reload", Action::Key(vk::F1 + 4))),
    ("full_screen", icon("\u{E740}", "Full screen", Action::Key(vk::F1 + 10))),
    ("zoom_out", chord("\u{E71F}", "Zoom out", &[CTRL, vk::OEM_MINUS])),
    ("zoom_in", chord("\u{E8A3}", "Zoom in", &[CTRL, vk::OEM_PLUS])),
    ("desktop", chord("\u{E7F4}", "Desktop", &[WIN, c(b'D')])),
    ("files", chord("\u{EC50}", "Files", &[WIN, c(b'E')])),
    ("run", chord("\u{E756}", "Run", &[WIN, c(b'R')])),
    ("dictate", chord("\u{E720}", "Dictate", &[WIN, c(b'H')])),
    ("previous", PREVIOUS),
    ("play", PLAY),
    ("next", NEXT),
    ("mute", icon("\u{E74F}", "Mute", Action::Key(vk::VOLUME_MUTE))),
    ("quieter", QUIETER),
    ("louder", LOUDER),
    ("commands", control("\u{E943}", "Commands", Control::Commands)),
    ("back", chord("\u{E72B}", "Back", &[ALT, vk::LEFT])),
    ("forward", chord("\u{E72A}", "Forward", &[ALT, vk::RIGHT])),
    ("close_tab", chord("\u{E711}", "Close tab", &[CTRL, c(b'W')])),
    ("next_tab", chord("\u{E8AB}", "Next tab", &[CTRL, vk::TAB])),
    ("reopen_tab", chord("\u{E81C}", "Reopen tab", &[CTRL, SHIFT, c(b'T')])),
    ("task_view", chord("\u{E8A9}", "Task view", &[WIN, vk::TAB])),
];

/// Whether something is playing, which brings its buttons to the action bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playing {
    #[default]
    Nothing,
    Paused,
    Yes,
}

/// The mini keyboard has no room for Esc and Tab among its keys.
pub const MINI_LEFT: &[Key] = &[wide("Esc", vk::ESCAPE, 1.0), wide("Tab", vk::TAB, 1.0), SELECT, COPY, PASTE, CLIPBOARD, STOP];
pub const MINI_RIGHT: &[Key] = &[NAVIGATE, FULL, SPLIT, TRACKPAD, SETTINGS, HIDE];

// ---- keys ----------------------------------------------------------------

pub const FUNCTION_ROW: &[Key] = &[
    wide("F1", vk::F1, 1.0),
    wide("F2", vk::F1 + 1, 1.0),
    wide("F3", vk::F1 + 2, 1.0),
    wide("F4", vk::F1 + 3, 1.0),
    wide("F5", vk::F1 + 4, 1.0),
    wide("F6", vk::F1 + 5, 1.0),
    wide("F7", vk::F1 + 6, 1.0),
    wide("F8", vk::F1 + 7, 1.0),
    wide("F9", vk::F1 + 8, 1.0),
    wide("F10", vk::F1 + 9, 1.0),
    wide("F11", vk::F1 + 10, 1.0),
    wide("F12", vk::F1 + 11, 1.0),
    wide("PrtSc", vk::SNAPSHOT, 1.25),
    wide("Ins", vk::INSERT, 1.0),
    wide("Pause", vk::PAUSE, 1.25),
];

const LEFT: Key = wide("\u{E76B}", vk::LEFT, 1.0).func("Home", vk::HOME);
const RIGHT: Key = wide("\u{E76C}", vk::RIGHT, 1.0).func("End", vk::END);
const UP: Key = wide("\u{E70E}", vk::UP, 1.0).func("PgUp", vk::PRIOR);
const DOWN: Key = wide("\u{E70D}", vk::DOWN, 1.0).func("PgDn", vk::NEXT);

pub const FULL_ROWS: [&[Key]; 5] = [
    &[
        wide("Esc", vk::ESCAPE, 1.0),
        key("`", "~", vk::OEM_3),
        key("1", "!", c(b'1')).func("F1", vk::F1),
        key("2", "@", c(b'2')).func("F2", vk::F1 + 1),
        key("3", "#", c(b'3')).func("F3", vk::F1 + 2),
        key("4", "$", c(b'4')).func("F4", vk::F1 + 3),
        key("5", "%", c(b'5')).func("F5", vk::F1 + 4),
        key("6", "^", c(b'6')).func("F6", vk::F1 + 5),
        key("7", "&", c(b'7')).func("F7", vk::F1 + 6),
        key("8", "*", c(b'8')).func("F8", vk::F1 + 7),
        key("9", "(", c(b'9')).func("F9", vk::F1 + 8),
        key("0", ")", c(b'0')).func("F10", vk::F1 + 9),
        key("-", "_", vk::OEM_MINUS).func("F11", vk::F1 + 10),
        key("=", "+", vk::OEM_PLUS).func("F12", vk::F1 + 11),
        wide("\u{E750}", vk::BACK, 1.5),
    ],
    &[
        wide("Tab", vk::TAB, 1.75),
        key("q", "", c(b'Q')).func("\u{E74F}", vk::VOLUME_MUTE),
        key("w", "", c(b'W')).func("\u{E993}", vk::VOLUME_DOWN),
        key("e", "", c(b'E')).func("\u{E995}", vk::VOLUME_UP),
        key("r", "", c(b'R')).func("\u{E892}", vk::MEDIA_PREV),
        key("t", "", c(b'T')).func("\u{E768}", vk::MEDIA_PLAY),
        key("y", "", c(b'Y')).func("\u{E893}", vk::MEDIA_NEXT),
        key("u", "", c(b'U')),
        key("i", "", c(b'I')).func("Ins", vk::INSERT),
        key("o", "", c(b'O')),
        key("p", "", c(b'P')).func("PrtSc", vk::SNAPSHOT),
        key("[", "{", vk::OEM_4).func("ScrLk", vk::SCROLL),
        key("]", "}", vk::OEM_6).func("Pause", vk::PAUSE),
        Key { units: 1.75, ..key("\\", "|", vk::OEM_5) },
    ],
    &[
        wide("Caps", vk::CAPITAL, 2.0),
        key("a", "", c(b'A')),
        key("s", "", c(b'S')),
        key("d", "", c(b'D')),
        key("f", "", c(b'F')),
        key("g", "", c(b'G')),
        key("h", "", c(b'H')),
        key("j", "", c(b'J')),
        key("k", "", c(b'K')),
        key("l", "", c(b'L')),
        key(";", ":", vk::OEM_1),
        key("'", "\"", vk::OEM_7),
        wide("\u{E751}", vk::RETURN, 2.5),
    ],
    &[
        modifier("\u{E752}", Mod::Shift, 2.5),
        key("z", "", c(b'Z')),
        key("x", "", c(b'X')),
        key("c", "", c(b'C')),
        key("v", "", c(b'V')),
        key("b", "", c(b'B')),
        key("n", "", c(b'N')),
        key("m", "", c(b'M')),
        key(",", "<", vk::OEM_COMMA),
        key(".", ">", vk::OEM_PERIOD),
        key("/", "?", vk::OEM_2),
        modifier("\u{E752}", Mod::Shift, 1.0),
        UP,
        // Remote Desktop turns Ctrl+Alt+End into Ctrl+Alt+Del on the remote machine.
        wide("Del", vk::DELETE, 1.0).func_chord("C-A-D", &[CTRL, ALT, vk::END]),
    ],
    &[
        modifier("Ctrl", Mod::Ctrl, 1.25),
        modifier("Fn", Mod::Fn, 1.25),
        modifier(WIN_LOGO, Mod::Win, 1.25),
        modifier("Alt", Mod::Alt, 1.25),
        wide("", vk::SPACE, 5.5),
        wide("Menu", vk::APPS, 1.0),
        modifier("Ctrl", Mod::Ctrl, 1.0),
        LEFT,
        DOWN,
        RIGHT,
    ],
];

const fn letter(label: &'static str) -> Key {
    key(label, "", label.as_bytes()[0] as u16 - 32)
}
fn letter_of(c: char) -> Key {
    FULL_ROWS.iter().flat_map(|r| r.iter()).find(|k| k.char() == Some(c)).copied().unwrap_or(SPLIT_LEFT[4][3])
}
/// Key `i` of row `row` on the full keyboard.
const fn same(row: usize, i: usize) -> Key {
    FULL_ROWS[row][i]
}

/// The two halves of the split keyboard, for the thumbs of the hands that hold the tablet.
///
/// Every key is where fingers expect it: the rows are offset from each other exactly as on the
/// full keyboard, which leaves the inner edges ragged. Only the keys at the outer edges are
/// narrower, to bring the letters within reach. What has no room is on the Fn layer.
pub const SPLIT_LEFT: [&[Key]; 5] = [
    &[
        wide("Esc", vk::ESCAPE, 0.75).func_chord("C-A-D", &[CTRL, ALT, vk::END]),
        Key { units: 0.75, ..same(0, 1) },
        same(0, 2), same(0, 3), same(0, 4), same(0, 5), same(0, 6),
    ],
    &[wide("Tab", vk::TAB, 1.25), same(1, 1), same(1, 2), same(1, 3), same(1, 4), same(1, 5)],
    &[wide("Caps", vk::CAPITAL, 1.5), letter("a"), letter("s"), letter("d"), letter("f"), letter("g")],
    &[modifier("\u{E752}", Mod::Shift, 2.0), letter("z"), letter("x"), letter("c"), letter("v"), letter("b")],
    &[
        modifier("Ctrl", Mod::Ctrl, 1.0),
        modifier("Fn", Mod::Fn, 1.0),
        modifier(WIN_LOGO, Mod::Win, 1.0),
        modifier("Alt", Mod::Alt, 1.0).func("Menu", vk::APPS),
        wide("", vk::SPACE, 3.0),
    ],
];
pub const SPLIT_RIGHT: [&[Key]; 5] = [
    &[same(0, 7), same(0, 8), same(0, 9), same(0, 10), same(0, 11), same(0, 12), same(0, 13)],
    &[
        same(1, 6),
        letter("u"),
        same(1, 8),
        letter("o"),
        same(1, 10),
        key("[", "{", vk::OEM_4).func("]", vk::OEM_6),
        wide("\u{E750}", vk::BACK, 1.25).func("Del", vk::DELETE),
    ],
    &[
        letter("h"),
        letter("j"),
        letter("k").func("ScrLk", vk::SCROLL),
        letter("l").func("Pause", vk::PAUSE),
        same(2, 10),
        same(2, 11),
        wide("\u{E751}", vk::RETURN, 1.0),
    ],
    &[
        letter("n"),
        letter("m"),
        same(3, 8),
        same(3, 9),
        key("/", "?", vk::OEM_2).func("\\", vk::OEM_5),
        modifier("\u{E752}", Mod::Shift, 1.5),
    ],
    &[wide("", vk::SPACE, 3.25), LEFT, DOWN, UP, RIGHT],
];
/// How many keys wide the halves are, and how far in each row of the right half starts.
const SPLIT_UNITS: [f32; 2] = [7.0, 7.25];
const SPLIT_INDENT: [[f32; 5]; 2] = [[0.0; 5], [0.25, 0.0, 0.25, 0.75, 0.0]];
/// Where the rows that both halves share are cut.
const FUNCTION_CUT: usize = 6;
const NAV_CUT: usize = 3;

/// Phone-style keyboard: symbols share the letter keys and are reached with Fn.
pub const MINI_ROWS: [&[Key]; 5] = [
    &[
        key("1", "!", c(b'1')).func("F1", vk::F1),
        key("2", "@", c(b'2')).func("F2", vk::F1 + 1),
        key("3", "#", c(b'3')).func("F3", vk::F1 + 2),
        key("4", "$", c(b'4')).func("F4", vk::F1 + 3),
        key("5", "%", c(b'5')).func("F5", vk::F1 + 4),
        key("6", "^", c(b'6')).func("F6", vk::F1 + 5),
        key("7", "&", c(b'7')).func("F7", vk::F1 + 6),
        key("8", "*", c(b'8')).func("F8", vk::F1 + 7),
        key("9", "(", c(b'9')).func("F9", vk::F1 + 8),
        key("0", ")", c(b'0')).func("F10", vk::F1 + 9),
        wide("\u{E750}", vk::BACK, 1.0).func("Del", vk::DELETE),
    ],
    &[
        key("q", "", c(b'Q')).func("`", vk::OEM_3),
        key("w", "", c(b'W')).func_chord("~", &[SHIFT, vk::OEM_3]),
        key("e", "", c(b'E')).func("=", vk::OEM_PLUS),
        key("r", "", c(b'R')).func_chord("+", &[SHIFT, vk::OEM_PLUS]),
        key("t", "", c(b'T')).func_chord("_", &[SHIFT, vk::OEM_MINUS]),
        key("y", "", c(b'Y')).func("\\", vk::OEM_5),
        key("u", "", c(b'U')).func_chord("|", &[SHIFT, vk::OEM_5]),
        key("i", "", c(b'I')).func("[", vk::OEM_4),
        key("o", "", c(b'O')).func("]", vk::OEM_6),
        key("p", "", c(b'P')).func("'", vk::OEM_7),
        key("-", "_", vk::OEM_MINUS).func_chord("\"", &[SHIFT, vk::OEM_7]),
    ],
    &[
        key("a", "", c(b'A')),
        key("s", "", c(b'S')),
        key("d", "", c(b'D')),
        key("f", "", c(b'F')),
        key("g", "", c(b'G')).func("Ins", vk::INSERT),
        key("h", "", c(b'H')).func_chord("{", &[SHIFT, vk::OEM_4]),
        key("j", "", c(b'J')).func_chord("}", &[SHIFT, vk::OEM_6]),
        key("k", "", c(b'K')).func(";", vk::OEM_1),
        key("l", "", c(b'L')).func_chord(":", &[SHIFT, vk::OEM_1]),
        wide("\u{E751}", vk::RETURN, 2.0),
    ],
    &[
        modifier("\u{E752}", Mod::Shift, 1.0),
        key("z", "", c(b'Z')),
        key("x", "", c(b'X')),
        key("c", "", c(b'C')),
        key("v", "", c(b'V')),
        key("b", "", c(b'B')),
        key("n", "", c(b'N')),
        key("m", "", c(b'M')),
        key(",", "<", vk::OEM_COMMA),
        key(".", ">", vk::OEM_PERIOD),
        key("/", "?", vk::OEM_2),
    ],
    &[
        modifier("Fn", Mod::Fn, 1.0),
        modifier("Ctrl", Mod::Ctrl, 1.0),
        Key { fn_label: WIN_LOGO, fn_action: Some(Action::Mod(Mod::Win)), ..modifier("Alt", Mod::Alt, 1.0) },
        wide("", vk::SPACE, 4.0),
        LEFT,
        DOWN,
        UP,
        RIGHT,
    ],
];

/// The navigation page: moving around apps and websites without typing.
pub const NAV_ROWS: [&[Key]; 5] = [
    &[
        icon("Esc", "Cancel", Action::Key(vk::ESCAPE)),
        chord("\u{E72B}", "Back", &[ALT, vk::LEFT]),
        chord("\u{E72A}", "Forward", &[ALT, vk::RIGHT]),
        icon("\u{E72C}", "Refresh", Action::Key(vk::F1 + 4)),
        chord("\u{E774}", "Address bar", &[CTRL, c(b'L')]),
        chord("\u{E721}", "Find", &[CTRL, c(b'F')]),
        chord("\u{E710}", "New tab", &[CTRL, c(b'T')]),
        chord("\u{E711}", "Close tab", &[CTRL, c(b'W')]),
    ],
    &[
        chord("\u{E892}", "Previous tab", &[CTRL, SHIFT, vk::TAB]),
        chord("\u{E893}", "Next tab", &[CTRL, vk::TAB]),
        chord("\u{E81C}", "Reopen tab", &[CTRL, SHIFT, c(b'T')]),
        chord("\u{E71F}", "Zoom out", &[CTRL, vk::OEM_MINUS]),
        chord("\u{E8A3}", "Zoom in", &[CTRL, vk::OEM_PLUS]),
        icon("\u{E740}", "Full screen", Action::Key(vk::F1 + 10)),
        chord("\u{E898}", "Top", &[CTRL, vk::HOME]),
        chord("\u{E896}", "Bottom", &[CTRL, vk::END]),
    ],
    &[
        chord("\u{E76B}", "Previous item", &[SHIFT, vk::TAB]),
        icon("\u{E76C}", "Next item", Action::Key(vk::TAB)),
        icon("\u{E73E}", "Tick / Space", Action::Key(vk::SPACE)),
        icon("PgUp", "Page up", Action::Key(vk::PRIOR)),
        icon("\u{E70E}", "Up", Action::Key(vk::UP)),
        icon("\u{E712}", "Right-click", Action::Key(vk::APPS)),
        chord("\u{E90C}", "Snap left", &[WIN, vk::LEFT]),
        chord("\u{E90D}", "Snap right", &[WIN, vk::RIGHT]),
    ],
    &[
        chord("\u{E7C4}", "Switch app", &[ALT, vk::TAB]),
        chord("\u{E8A9}", "All windows", &[WIN, vk::TAB]),
        chord(WIN_LOGO, "Start", &[WIN]),
        icon("\u{E76B}", "Left", Action::Key(vk::LEFT)),
        icon("\u{E751}", "Open", Action::Key(vk::RETURN)),
        icon("\u{E76C}", "Right", Action::Key(vk::RIGHT)),
        chord("\u{E922}", "Maximize", &[WIN, vk::UP]),
        chord("\u{E921}", "Minimize", &[WIN, vk::DOWN]),
    ],
    &[
        control("abc", "Letters", Control::Navigate),
        icon("\u{E700}", "App menu", Action::Key(vk::F1 + 9)),
        chord("\u{E7F4}", "Desktop", &[WIN, c(b'D')]),
        icon("PgDn", "Page down", Action::Key(vk::NEXT)),
        icon("\u{E70D}", "Down", Action::Key(vk::DOWN)),
        icon("\u{E8AB}", "Next area", Action::Key(vk::F1 + 5)),
        chord("\u{E74E}", "Save", &[CTRL, c(b'S')]),
        chord("\u{E8BB}", "Close app", &[ALT, vk::F1 + 3]),
    ],
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(&self, d: f32) -> Self {
        Self::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    /// Slice `i` of `n` equal ones side by side; together they cover the rect exactly.
    pub fn slice(&self, i: usize, n: usize) -> Rect {
        let at = |i: usize| (self.w * i as f32 / n as f32).round();
        Rect::new(self.x + at(i), self.y, at(i + 1) - at(i), self.h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Bar,
    Keys,
    /// Keys of the navigation page, drawn as an icon with its name.
    Nav,
}

#[derive(Clone, Copy, Debug)]
pub struct PlacedKey {
    pub key: Key,
    pub zone: Zone,
    /// What is drawn.
    pub face: Rect,
    /// What is touchable: the face plus its share of the gaps, so there are no dead spots.
    pub hit: Rect,
    /// Left or right hand; also which way the BlackBerry caps are sculpted.
    pub left_half: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub panel: Rect,
    pub surface: Rect,
    pub left: Rect,
    pub right: Rect,
    pub wheel: Option<Wheel>,
}

/// The slim strip for scrolling with one thumb: slide along it, or hold one of its ends.
#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    pub face: Rect,
    /// Wider than what is drawn, right to the edge.
    pub hit: Rect,
    pub up: Rect,
    pub down: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelPart {
    Up,
    Track,
    Down,
}

impl Wheel {
    fn part(&self, y: f32) -> WheelPart {
        match () {
            _ if y < self.up.bottom() => WheelPart::Up,
            _ if y >= self.down.y => WheelPart::Down,
            _ => WheelPart::Track,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Key(usize),
    /// Drags the floating mini keyboard.
    Grip,
    /// Its bottom right corner.
    Resize,
    Pad,
    PadLeft,
    PadRight,
    Wheel(WheelPart),
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub mode: Mode,
    pub nav: bool,
    pub width: f32,
    pub height: f32,
    /// The short side of the screen. It decides how wide the keys are, so that they are the
    /// same whichever way the tablet is held.
    short: f32,
    pub scale: f32,
    /// Space between keys in pixels.
    pub gap: f32,
    pub keys: Vec<PlacedKey>,
    /// Every row of keys, for the BlackBerry frets.
    pub rows: Vec<Rect>,
    /// Where word suggestions go, over the left part of the action bar.
    pub strip: Rect,
    /// Free part of the action bar, where the name of a pressed button or a song is shown.
    pub caption: Rect,
    /// Where the clipboard or the command keys are while open: in the place of the trackpad.
    pub side: Option<Rect>,
    /// The part with the buttons for whatever is playing; empty if nothing is.
    pub media: Rect,
    pub grip: Option<Rect>,
    pub resize: Option<Rect>,
    pub pad: Option<Pad>,
}

const BAR_H: f32 = 52.0;
const FUNCTION_H: f32 = 0.68;
const PAD_BELOW_H: f32 = 220.0;
/// How much wider the trackpad may get when the tablet is held sideways.
const PAD_EXTRA_W: f32 = 300.0;
const MINI_PAD_H: f32 = 176.0;
const MINI_BAR_H: f32 = 46.0;
/// Width of a letter on the split keyboard, about what it is on the full one next to its
/// trackpad. A thumb reaches all of them without moving the hand.
const SPLIT_KEY_W: f32 = 64.0;
/// What stays free between the halves, however large they are.
const SPLIT_MIDDLE_W: f32 = 176.0;
/// The strip under the mini keyboard that moves and resizes it.
/// Slim, but its touchable area is wider.
const WHEEL_W: f32 = 28.0;
const HANDLE_H: f32 = 26.0;
pub const MINI_DEFAULT: (i32, i32) = (680, 370);
pub const MINI_MIN: (i32, i32) = (520, 280);
pub const MINI_MAX: (i32, i32) = (1100, 620);

/// Window size in pixels. Docked modes always span the full width.
pub fn window_size(s: &Settings, screen_w: i32, screen_h: i32, scale: f32) -> (i32, i32) {
    let pad = s.on(Item::Trackpad) || s.clips;
    if s.mode == Mode::Mini {
        let (w, h) = s.mini_size.unwrap_or(MINI_DEFAULT);
        let h = h as f32 + if pad { MINI_PAD_H * s.pad_size() } else { 0.0 };
        return (((w as f32 * scale) as i32).min(screen_w), ((h * scale) as i32).min(screen_h));
    }
    let rows = 5.0 + if s.on(Item::FunctionRow) { FUNCTION_H } else { 0.0 };
    let below = if pad && s.mode == Mode::Full && s.place() == Place::Below { PAD_BELOW_H * s.pad_size() } else { 0.0 };
    let height = BAR_H + rows * s.row_height() + s.gap() + below + s.lift();
    // However large the keys, leave most of the screen to the apps.
    (screen_w, ((height * scale).round() as i32).min(screen_h * 55 / 100))
}

/// Keys that move the caret, and so extend the selection in select mode.
pub fn is_navigation(code: u16) -> bool {
    (vk::PRIOR..=vk::DOWN).contains(&code)
}

/// Whether holding the key repeats it.
pub fn repeats(action: Action) -> bool {
    match action {
        Action::Key(code) => {
            !matches!(code, vk::CAPITAL | vk::ESCAPE | vk::APPS | vk::SNAPSHOT)
                && code != vk::VOLUME_MUTE
                && !(vk::MEDIA_NEXT..=vk::MEDIA_PLAY).contains(&code)
        }
        Action::Chord(keys) => {
            matches!(keys, [SHIFT, vk::TAB] | [CTRL, vk::OEM_PLUS | vk::OEM_MINUS])
        }
        _ => false,
    }
}

fn own_each<'a>(rows: &[&'a [Key]], part: impl Fn(&'a [Key]) -> &'a [Key]) -> Vec<Vec<Key>> {
    rows.iter().map(|r| part(r).to_vec()).collect()
}

fn own(rows: &[&[Key]]) -> Vec<Vec<Key>> {
    own_each(rows, |r| r)
}

/// How far a finger typically lands from where it was meant to, in keys.
const SPREAD: f32 = 0.42;
/// Letters further away than this are not worth considering.
const NEAR: f32 = 1.7;

impl Layout {
    /// `short` is the short side of the screen.
    pub fn new(s: &Settings, nav: bool, width: f32, height: f32, short: f32, scale: f32) -> Self {
        let empty = Rect::default();
        let mut l = Self {
            mode: s.mode,
            nav,
            width,
            height,
            short,
            scale,
            gap: (s.gap() * scale).round(),
            keys: Vec::new(),
            rows: Vec::new(),
            strip: empty,
            caption: empty,
            media: empty,
            side: None,
            grip: None,
            resize: None,
            pad: None,
        };
        let all = Rect::new(0.0, 0.0, width, height);
        match s.mode {
            Mode::Full => l.build_full(s, all),
            Mode::Split => l.build_split(s, all),
            Mode::Mini => l.build_mini(s, all),
        }
        l
    }

    /// A few keys in `area`, to show what a theme looks like.
    pub fn sample(area: Rect, scale: f32, large: bool) -> Self {
        let gap = (if large { 6.0 } else { 4.0 } * scale).round();
        let mut l = Self::new(&Settings::default().with(Item::Trackpad, 0), false, 1.0, 1.0, 1.0, scale);
        (l.gap, l.pad) = (gap, None);
        l.keys.clear();
        l.rows.clear();
        let enter = wide("\u{E751}", vk::RETURN, 1.5);
        let shift = modifier("\u{E752}", Mod::Shift, 1.5);
        let rows: Vec<Vec<Key>> = if large {
            vec![
                "qwerty".chars().map(letter_of).collect(),
                vec![shift, letter("s"), letter("d"), letter("f"), enter],
                vec![modifier("Fn", Mod::Fn, 1.0), same(3, 8), wide("", vk::SPACE, 3.0), wide("\u{E750}", vk::BACK, 1.0)],
            ]
        } else {
            vec!["qwert".chars().map(letter_of).collect(), vec![shift, wide("", vk::SPACE, 2.0), enter]]
        };
        l.place(&rows, &vec![1.0; rows.len()], area, Zone::Keys);
        l
    }

    fn px(&self, dip: f32) -> f32 {
        (dip * self.scale).round()
    }

    /// The rows for this page, with their relative heights.
    fn page(&self, s: &Settings) -> (Vec<Vec<Key>>, Vec<f32>, Zone) {
        if self.nav {
            return (own(&NAV_ROWS), vec![1.0; 5], Zone::Nav);
        }
        if self.mode == Mode::Mini {
            return (own(&MINI_ROWS), vec![1.0; 5], Zone::Keys);
        }
        let (mut rows, mut weights) = (own(&FULL_ROWS), vec![1.0; 5]);
        if s.on(Item::FunctionRow) {
            rows.insert(0, FUNCTION_ROW.to_vec());
            weights.insert(0, FUNCTION_H);
        }
        (rows, weights, Zone::Keys)
    }

    /// The same for the two halves of the split keyboard.
    fn split_page(&self, s: &Settings) -> ([Vec<Vec<Key>>; 2], Vec<f32>, Zone) {
        let cut = |rows: &[&[Key]], at: usize| [own_each(rows, |r| &r[..at]), own_each(rows, |r| &r[at..])];
        if self.nav {
            return (cut(&NAV_ROWS, NAV_CUT), vec![1.0; 5], Zone::Nav);
        }
        let mut halves = [own(&SPLIT_LEFT), own(&SPLIT_RIGHT)];
        let mut weights = vec![1.0; 5];
        if s.on(Item::FunctionRow) {
            // What comes after F12 is on the Fn layer.
            halves[0].insert(0, FUNCTION_ROW[..FUNCTION_CUT].to_vec());
            halves[1].insert(0, FUNCTION_ROW[FUNCTION_CUT..12].to_vec());
            weights.insert(0, FUNCTION_H);
        }
        (halves, weights, Zone::Keys)
    }

    /// What goes on the action bar: on the left, for media, and on the right.
    fn bar_keys(&self, s: &Settings) -> [Vec<Key>; 3] {
        let small = self.mode == Mode::Mini;
        let keys = |side: &[u8]| side.iter().map(|t| TOOLS[*t as usize].1).collect::<Vec<_>>();
        let (mut left, mut right) = (keys(&s.bar.left), keys(&s.bar.right));
        if small && s.bar == Bar::default() {
            (left, right) = (MINI_LEFT.to_vec(), MINI_RIGHT.to_vec());
        } else if small {
            // Its own keys come first; the button for this mode would do nothing.
            let own = &MINI_LEFT[..2];
            let more = |k: &Key| k.action != MINI.action && own.iter().all(|o| o.action != k.action);
            left = own.iter().copied().chain(left.into_iter().filter(more)).collect();
            right.retain(more);
        }
        if self.mode != Mode::Full && !left.iter().chain(&right).any(|k| k.action == FULL.action) {
            right.insert(0, FULL); // the way back
        }
        let toggle = if s.media == Playing::Yes { PAUSE } else { PLAY };
        let mut media = match s.media {
            Playing::Nothing => vec![],
            _ if small => vec![toggle, NEXT],
            _ => vec![toggle, NEXT, QUIETER, LOUDER],
        };
        media.retain(|k| !left.iter().chain(&right).any(|x| x.action == k.action));
        [left, media, right]
    }

    /// Takes the action bar off the top and returns the rest.
    fn build_bar(&mut self, s: &Settings, all: Rect) -> Rect {
        let small = self.mode == Mode::Mini;
        let [mut left, mut media, right] = self.bar_keys(s);
        let side = self.px(4.0);
        let room = all.w - 2.0 * side;
        // Buttons get smaller only up to a point; then the last ones on the left have to go.
        let most = ((room / self.px(47.0)) as usize).max(if small { 13 } else { 0 });
        left.truncate(most.saturating_sub(media.len() + right.len()));
        let spare = room - self.px(56.0) * (left.len() + media.len() + right.len()) as f32;
        if !media.is_empty() && !small && spare >= self.px(56.0) && !left.iter().chain(&right).any(|k| k.action == PREVIOUS.action) {
            media.insert(0, PREVIOUS);
        }
        // The first few on the left stay within reach while suggestions show. Where there is
        // little room, the buttons on the right make way too, except the last one, Hide.
        let first = left.len().min(if small { 5 } else { 4 });
        let h = self.px(if small { MINI_BAR_H } else { BAR_H });
        let n = left.len() + media.len() + right.len();
        let each = self.px(56.0).min((room / n as f32).floor());
        let wide = |keys: &[Key]| each * keys.len() as f32;
        let right_x = all.right() - side - wide(&right);
        let media_x = right_x - wide(&media);
        for (keys, x0) in [(&left, all.x + side), (&media, media_x), (&right, right_x)] {
            for (i, k) in keys.iter().enumerate() {
                let hit = Rect::new(x0 + each * i as f32, all.y, each, h);
                let face = Rect::new(hit.x + self.px(2.0), hit.y + self.px(5.0), hit.w - self.px(4.0), h - self.px(8.0));
                self.keys.push(PlacedKey { key: *k, zone: Zone::Bar, face, hit, left_half: x0 < media_x });
            }
        }
        self.media = Rect::new(media_x, all.y, wide(&media), h);
        let free_x = all.x + side + wide(&left);
        self.caption = Rect::new(free_x, all.y, media_x - free_x, h);
        let strip_x = all.x + side + each * first as f32;
        let strip_end = if small { all.right() - side - each } else { media_x };
        self.strip = Rect::new(strip_x, all.y, strip_end - strip_x, h);
        Rect::new(all.x, all.y + h, all.w, all.h - h)
    }

    fn build_full(&mut self, s: &Settings, all: Rect) {
        // Sideways, everything keeps its size and moves to the middle. Only a trackpad beside
        // the keys makes use of some of the extra room.
        let upright = all.w.min(self.short);
        let panel = s.on(Item::Trackpad) || s.clips;
        let beside = panel && s.place() != Place::Below;
        let extra = if beside { (all.w - upright).min(self.px(PAD_EXTRA_W)) } else { 0.0 };
        let block_w = upright + extra;
        let block = Rect { x: ((all.w - block_w) / 2.0).round(), w: block_w, ..all };
        let mut area = self.build_bar(s, block);
        if panel {
            // The buttons on the right get used with the thumb, so keep pad and keys well apart.
            let w = (upright * 0.26).clamp(self.px(230.0), self.px(460.0)) * s.pad_size();
            let w = w.round().clamp(self.px(if s.clips { LEAST_W } else { 170.0 }), (upright * 0.45).round()) + extra;
            let panel = match s.place() {
                Place::Right => {
                    area.w -= w;
                    Rect::new(area.right(), area.y, w, area.h)
                }
                Place::Left => {
                    let panel = Rect { w, ..area };
                    area = Rect { x: panel.right(), w: area.w - w, ..area };
                    panel
                }
                Place::Below => {
                    let h = (area.h * 0.52).round().min(self.px(PAD_BELOW_H * s.pad_size()));
                    area.h -= h;
                    Rect::new(area.x, area.bottom(), area.w, h)
                }
            };
            self.fill_panel(s, panel, (s.place() == Place::Below).then_some(0.62));
        }
        let (rows, weights, zone) = self.page(s);
        self.place(&rows, &weights, area, zone);
    }

    fn build_split(&mut self, s: &Settings, all: Rect) {
        let mut area = self.build_bar(s, all);
        area.h -= self.px(s.lift()).min(area.h * 0.4);
        // The halves keep their size however wide the screen is; the thumbs do not grow with it.
        let [l_units, r_units] = SPLIT_UNITS;
        let room = (self.short - self.px(if s.clips { LEAST_W } else { SPLIT_MIDDLE_W })) / (l_units + r_units);
        let unit = (SPLIT_KEY_W * s.thumb_reach() * self.scale).min(room);
        let [left_w, right_w] = SPLIT_UNITS.map(|n| (n * unit).round());
        let ([left, right], weights, zone) = self.split_page(s);
        let left_area = Rect { w: left_w, ..area };
        let right_area = Rect { x: area.right() - right_w, w: right_w, ..area };
        for (rows, area, units, indent) in
            [(&left, left_area, l_units, SPLIT_INDENT[0]), (&right, right_area, r_units, SPLIT_INDENT[1])]
        {
            // The pages that are not letters fill their half evenly.
            let from = if zone == Zone::Keys { rows.len() - indent.len() } else { rows.len() };
            self.place_with(rows, &weights, area, zone, |r| Some((indent[r.checked_sub(from)?], units)));
        }
        for k in self.keys.iter_mut().filter(|k| k.zone != Zone::Bar) {
            k.left_half = k.hit.x < left_w;
        }
        if s.on(Item::Trackpad) || s.clips {
            // Its buttons are at the bottom, next to where the thumbs are.
            self.fill_panel(s, Rect { x: left_w, w: area.w - left_w - right_w, ..area }, None);
        }
    }

    fn build_mini(&mut self, s: &Settings, all: Rect) {
        let handle_h = self.px(HANDLE_H);
        let corner = self.px(64.0);
        let handle = Rect::new(0.0, all.h - handle_h, all.w, handle_h);
        self.grip = Some(Rect { w: handle.w - corner, ..handle });
        self.resize = Some(Rect { x: handle.right() - corner, w: corner, ..handle });

        let mut area = self.build_bar(s, Rect { h: all.h - handle_h, ..all });
        if s.on(Item::Trackpad) || s.clips {
            let h = self.px(MINI_PAD_H * s.pad_size());
            let panel = Rect { h, ..area };
            self.fill_panel(s, panel, Some(0.66));
            area = Rect { y: area.y + h, h: area.h - h, ..area };
        }
        let (rows, weights, zone) = self.page(s);
        self.place(&rows, &weights, area, zone);
    }

    /// The trackpad goes here, or the clipboard while that is open.
    fn fill_panel(&mut self, s: &Settings, panel: Rect, beside: Option<f32>) {
        if s.clips {
            self.side = Some(panel);
        } else {
            self.pad = Some(self.make_pad(s, panel, beside));
        }
    }

    /// `beside` is the share of the trackpad itself if its buttons are on both sides of it.
    fn make_pad(&self, s: &Settings, panel: Rect, beside: Option<f32>) -> Pad {
        let (g, w) = (self.gap, self.px(WHEEL_W));
        let side = s.wheel_side();
        let rest = match side {
            None => panel,
            Some(Side::Left) => Rect { x: panel.x + g + w, w: panel.w - g - w, ..panel },
            Some(Side::Right) => Rect { w: panel.w - g - w, ..panel },
        };
        let wheel = side.map(|side| {
            let left = side == Side::Left;
            let x = if left { panel.x + g } else { panel.right() - g - w };
            let face = Rect::new(x, panel.y + g, w, panel.h - 2.0 * g);
            let half = (g / 2.0).round();
            let hit = Rect { x: if left { panel.x } else { x - half }, w: w + g + half, ..panel };
            let end = self.px(48.0).min((face.h * 0.3).round());
            Wheel { face, hit, up: Rect { h: end, ..face }, down: Rect { y: face.bottom() - end, h: end, ..face } }
        });
        let pad = match beside {
            Some(share) => self.pad_with_buttons_beside(rest, (rest.w * share).round()),
            None => self.pad_with_buttons_below(rest),
        };
        Pad { panel, wheel, ..pad }
    }

    fn pad_with_buttons_below(&self, panel: Rect) -> Pad {
        let g = self.gap;
        let inner = panel.inset(g);
        let button_h = (inner.h * 0.18).round().max(self.px(44.0));
        let half = ((inner.w - g) / 2.0).round();
        let y = inner.bottom() - button_h;
        Pad {
            panel,
            surface: Rect { h: inner.h - button_h - g, ..inner },
            left: Rect::new(inner.x, y, half, button_h),
            right: Rect::new(inner.x + half + g, y, inner.w - half - g, button_h),
            wheel: None,
        }
    }

    /// Like the phones: trackpad in the middle, a button on each side.
    fn pad_with_buttons_beside(&self, panel: Rect, surface_w: f32) -> Pad {
        let g = self.gap;
        let inner = panel.inset(g);
        let side = ((inner.w - surface_w) / 2.0 - g).round();
        Pad {
            panel,
            surface: Rect::new(inner.x + side + g, inner.y, inner.w - 2.0 * (side + g), inner.h),
            left: Rect { w: side, ..inner },
            right: Rect { x: inner.right() - side, w: side, ..inner },
            wheel: None,
        }
    }

    fn place(&mut self, rows: &[Vec<Key>], weights: &[f32], area: Rect, zone: Zone) {
        self.place_with(rows, weights, area, zone, |_| None);
    }

    /// `span` says how many keys into the area a row starts, and how many the area is wide.
    /// Without it the row fills the area.
    fn place_with(&mut self, rows: &[Vec<Key>], weights: &[f32], area: Rect, zone: Zone, span: impl Fn(usize) -> Option<(f32, f32)>) {
        let half = self.gap / 2.0;
        let inner = area.inset(half);
        let total: f32 = weights.iter().sum();
        let mut used_h = 0.0;
        for (r, row) in rows.iter().enumerate() {
            let y0 = (inner.y + inner.h * used_h / total).round();
            used_h += weights[r];
            let y1 = (inner.y + inner.h * used_h / total).round();
            // Edge keys can be touched right up to the edge of the area.
            let hit_top = if r == 0 { area.y } else { y0 };
            let hit_bottom = if r == rows.len() - 1 { area.bottom() } else { y1 };
            self.rows.push(Rect::new(area.x, hit_top, area.w, hit_bottom - hit_top));

            let (mut used, units) = span(r).unwrap_or_else(|| (0.0, row.iter().map(|k| k.units).sum()));
            for (i, k) in row.iter().enumerate() {
                let x0 = (inner.x + inner.w * used / units).round();
                used += k.units;
                let x1 = (inner.x + inner.w * used / units).round();
                let hit_left = if i == 0 { area.x } else { x0 };
                let hit_right = if i == row.len() - 1 { area.right() } else { x1 };
                self.keys.push(PlacedKey {
                    key: *k,
                    zone,
                    face: Rect::new(x0 + half, y0 + half, x1 - x0 - self.gap, y1 - y0 - self.gap),
                    hit: Rect::new(hit_left, hit_top, hit_right - hit_left, hit_bottom - hit_top),
                    left_half: (x0 + x1) / 2.0 < area.x + area.w / 2.0,
                });
            }
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Target> {
        if self.resize.is_some_and(|g| g.contains(x, y)) {
            return Some(Target::Resize);
        }
        if self.grip.is_some_and(|g| g.contains(x, y)) {
            return Some(Target::Grip);
        }
        if let Some(i) = self.keys.iter().position(|k| k.hit.contains(x, y)) {
            return Some(Target::Key(i));
        }
        let p = self.pad.as_ref().filter(|p| p.panel.contains(x, y))?;
        if let Some(w) = p.wheel.filter(|w| w.hit.contains(x, y)) {
            return Some(Target::Wheel(w.part(y)));
        }
        // Everything around the buttons belongs to one of the three.
        let reach = self.gap;
        let near = |r: Rect| Rect::new(r.x - reach, r.y - reach / 2.0, r.w + 2.0 * reach, r.h + 2.0 * reach).contains(x, y);
        Some(match (near(p.left), near(p.right)) {
            _ if p.surface.contains(x, y) => Target::Pad,
            (true, false) => Target::PadLeft,
            (false, true) => Target::PadRight,
            (true, true) if x < p.panel.center().0 => Target::PadLeft,
            (true, true) => Target::PadRight,
            _ => Target::Pad,
        })
    }

    /// How unlikely it is that a tap here was meant for this key; 0 is a perfect hit.
    fn miss_cost(&self, k: &PlacedKey, ch: char, x: f32, y: f32, aim: &Aim) -> f32 {
        let (cx, cy) = k.face.center();
        // Wide keys count as a letter-sized spot in their middle.
        let w = (k.face.w + self.gap).min(k.hit.h * 1.6);
        let (mx, my) = aim.miss(!k.left_half, ch);
        let (dx, dy) = ((x - cx) / w - mx, (y - cy) / k.hit.h - my);
        (dx * dx + dy * dy) / (2.0 * SPREAD * SPREAD)
    }

    /// Like `hit`, but corrects for where this person's taps land and, near the edge between
    /// two keys, prefers the likelier letter. `bonus` is at most about 1 and moves an edge by
    /// up to a fifth of a key, so a tap on the middle of a key always gets that key.
    pub fn aimed(&self, x: f32, y: f32, aim: &Aim, bonus: impl Fn(char) -> f32) -> Option<Target> {
        let raw = self.hit(x, y);
        let Some(Target::Key(i)) = raw else { return raw };
        if self.keys[i].key.char().is_none() {
            return raw;
        }
        self.keys
            .iter()
            .enumerate()
            .filter(|(_, k)| k.zone == Zone::Keys)
            .filter_map(|(i, k)| Some((i, k, k.key.char()?)))
            .map(|(i, k, ch)| (i, self.miss_cost(k, ch, x, y, aim) - bonus(ch)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| Target::Key(i))
    }

    /// The letters a tap here may have been meant for, with `miss_cost`.
    pub fn letters_near(&self, x: f32, y: f32, aim: &Aim) -> Vec<(char, f32)> {
        let limit = NEAR * NEAR / (2.0 * SPREAD * SPREAD);
        self.keys
            .iter()
            .filter(|k| k.zone == Zone::Keys)
            .filter_map(|k| Some((k, k.key.char().filter(char::is_ascii_lowercase)?)))
            .map(|(k, ch)| (ch, self.miss_cost(k, ch, x, y, aim)))
            .filter(|(_, cost)| *cost < limit)
            .collect()
    }

    /// Where a tap landed relative to the middle of the key for `ch`, in keys, and which hand.
    pub fn offset_from(&self, ch: char, x: f32, y: f32) -> Option<(bool, f32, f32)> {
        let k = self.keys.iter().find(|k| k.zone == Zone::Keys && k.key.char() == Some(ch))?;
        let (cx, cy) = k.face.center();
        Some((!k.left_half, (x - cx) / (k.face.w + self.gap), (y - cy) / k.hit.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [Mode; 3] = [Mode::Full, Mode::Split, Mode::Mini];

    /// Every mode, orientation, trackpad position and page.
    fn all_layouts() -> Vec<Layout> {
        let mut out = Vec::new();
        for mode in MODES {
            for (sw, sh) in [(1600, 2560), (2560, 1600)] {
                for (pad, place, row) in [(1, 0, 0), (1, 1, 1), (1, 2, 0), (0, 0, 1)] {
                    for nav in [false, true] {
                        let s = Settings { mode, ..Settings::default() }
                            .with(Item::Trackpad, pad)
                            .with(Item::Place, place)
                            .with(Item::FunctionRow, row);
                        let (w, h) = window_size(&s, sw, sh, 1.25);
                        out.push(Layout::new(&s, nav, w as f32, h as f32, 1600.0, 1.25));
                    }
                }
            }
        }
        out
    }

    fn sendable(rows: &[&[Key]]) -> Vec<Action> {
        rows.iter().flat_map(|r| r.iter()).flat_map(|k| [Some(k.action), k.fn_action]).flatten().collect()
    }

    fn full() -> Layout {
        Layout::new(&Settings::default(), false, 1600.0, 520.0, 1600.0, 1.25)
    }

    #[test]
    fn rows_line_up() {
        for row in FULL_ROWS.iter().chain([&FUNCTION_ROW]) {
            assert_eq!(row.iter().map(|k| k.units).sum::<f32>(), 15.5);
        }
        for row in MINI_ROWS {
            assert_eq!(row.iter().map(|k| k.units).sum::<f32>(), 11.0);
        }
        for row in NAV_ROWS {
            assert_eq!(row.len(), 8);
        }
        for half in [SPLIT_LEFT, SPLIT_RIGHT] {
            for (r, row) in half.iter().enumerate() {
                assert!(row.iter().map(|k| k.units).sum::<f32>() <= 7.25, "row {r}");
            }
        }
    }

    #[test]
    fn no_dead_spots_among_the_keys() {
        for l in all_layouts() {
            // Only the free part of the action bar and an empty split middle do nothing.
            let top = l.caption.h;
            // Sideways, the full keyboard has empty space on both sides.
            let used = l.keys.iter().map(|k| k.hit).chain(l.pad.map(|p| p.panel));
            let (left, right) = used.fold((l.width, 0.0f32), |(a, b), r| (a.min(r.x), b.max(r.right())));
            assert!(left == 0.0 && right == l.width || l.mode == Mode::Full && l.width == 2560.0);
            for y in (top as i32..l.height as i32).step_by(3) {
                for x in (left as i32..right as i32).step_by(3) {
                    let hit = l.hit(x as f32, y as f32);
                    assert!(hit.is_some() || (l.mode == Mode::Split && l.pad.is_none()), "{:?} nav={} at {x},{y}", l.mode, l.nav);
                }
            }
        }
    }

    #[test]
    fn keys_do_not_overlap() {
        for l in all_layouts() {
            for (i, a) in l.keys.iter().enumerate() {
                let (cx, cy) = a.hit.center();
                assert_eq!(l.hit(cx, cy), Some(Target::Key(i)), "{:?} {}", l.mode, a.key.label);
                for b in &l.keys[i + 1..] {
                    let apart = a.hit.right() <= b.hit.x
                        || b.hit.right() <= a.hit.x
                        || a.hit.bottom() <= b.hit.y
                        || b.hit.bottom() <= a.hit.y;
                    assert!(apart, "{:?}: {} overlaps {}", l.mode, a.key.label, b.key.label);
                }
                let inside = a.hit.x >= 0.0 && a.hit.right() <= l.width && a.hit.bottom() <= l.height;
                assert!(inside && a.face.w > 0.0 && a.face.h > 0.0, "{:?} {}", l.mode, a.key.label);
            }
        }
    }

    #[test]
    fn keys_stay_finger_sized() {
        // The Pad 5 has about 10.8 pixels per millimetre.
        for l in all_layouts() {
            for k in &l.keys {
                let (w, h) = (k.hit.w / 10.8, k.hit.h / 10.8);
                assert!(w >= 5.4 && h >= 4.8, "{:?} nav={}: {} is {w:.1} x {h:.1} mm", l.mode, l.nav, k.key.label);
            }
        }
    }

    #[test]
    fn mini_works_at_every_size() {
        for size in [MINI_MIN, MINI_DEFAULT, MINI_MAX] {
            let s = Settings { mode: Mode::Mini, mini_size: Some(size), ..Settings::default() };
            let (w, h) = window_size(&s, 1600, 2560, 1.25);
            let l = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25);
            assert!(l.keys.iter().all(|k| k.hit.w / 10.8 >= 4.4 && k.face.h > 20.0), "{size:?}");
        }
    }

    #[test]
    fn every_mode_can_reach_the_others_and_the_settings() {
        for l in all_layouts() {
            for m in MODES.into_iter().filter(|m| *m != l.mode) {
                assert!(l.keys.iter().any(|k| k.key.action == Action::Control(Control::Mode(m))));
            }
            for c in [Control::Settings, Control::Hide, Control::Trackpad, Control::Navigate, Control::Clipboard] {
                assert!(l.keys.iter().any(|k| k.key.action == Action::Control(c)));
            }
        }
    }

    #[test]
    fn the_clipboard_takes_the_place_of_the_trackpad() {
        for mode in MODES {
            for (sw, sh) in [(1600, 2560), (2560, 1600)] {
                for place in 0..Item::Place.spec().options().len() as i32 {
                    let make = |pad: i32, clips: bool| {
                        let s = Settings { mode, clips, ..Settings::default() }.with(Item::Trackpad, pad).with(Item::Place, place);
                        let (w, h) = window_size(&s, sw, sh, 1.25);
                        Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25)
                    };
                    let (before, open) = (make(1, false), make(1, true));
                    let side = open.side.unwrap();
                    let panel = before.pad.unwrap().panel;
                    assert_eq!((side.x, side.y, side.w, side.h), (panel.x, panel.y, panel.w, panel.h), "{mode:?}");
                    assert!(open.pad.is_none() && before.side.is_none());
                    assert!(side.w >= LEAST_W * 1.25 && side.h >= 170.0 * 1.25, "{mode:?} {place} {side:?}");
                    // The keys stay where they are.
                    for (a, b) in before.keys.iter().zip(&open.keys) {
                        assert_eq!((a.hit.x, a.hit.y, a.hit.w), (b.hit.x, b.hit.y, b.hit.w), "{mode:?} {}", a.key.label);
                    }
                    // Without a trackpad the keys make room for it, but only while it is open.
                    let squeezed = make(0, true);
                    assert_eq!(squeezed.side.unwrap().w, side.w);
                    assert!(squeezed.keys.iter().all(|k| k.hit.right() <= squeezed.width && k.hit.w / 10.8 >= 3.9));
                }
            }
        }
    }

    #[test]
    fn one_thumb_can_scroll() {
        for mode in MODES {
            for side in [1, 2] {
                for (sw, sh) in [(1600, 2560), (2560, 1600)] {
                    for place in 0..Item::Place.spec().options().len() as i32 {
                        let s = Settings { mode, ..Settings::default() }.with(Item::Wheel, side).with(Item::Place, place);
                        let (w, h) = window_size(&s, sw, sh, 1.25);
                        let l = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25);
                        let p = l.pad.unwrap();
                        let wheel = p.wheel.unwrap();
                        assert!(wheel.hit.w / 10.8 >= 4.0 && wheel.up.h / 10.8 >= 3.8, "{mode:?} {wheel:?}");
                        for (part, r) in [(WheelPart::Up, wheel.up), (WheelPart::Down, wheel.down), (WheelPart::Track, wheel.face)] {
                            let (x, y) = r.center();
                            assert_eq!(l.hit(x, y), Some(Target::Wheel(part)), "{mode:?} {side} {place}");
                        }
                        for (r, t) in [(p.surface, Target::Pad), (p.left, Target::PadLeft), (p.right, Target::PadRight)] {
                            assert_eq!(l.hit(r.center().0, r.center().1), Some(t));
                            assert!(r.x >= wheel.face.right() || r.right() <= wheel.face.x, "they do not overlap");
                        }
                        // In the full keyboard with everything as it comes, the edge of the screen is part of it.
                        if mode == Mode::Full && place == 0 && side == 2 && sw < sh {
                            assert_eq!(l.hit(w as f32 - 1.0, wheel.face.center().1), Some(Target::Wheel(WheelPart::Track)));
                        }
                    }
                }
            }
            assert!(Settings { mode, ..Settings::default() }.wheel_side().is_some(), "on to begin with");
        }
    }

    #[test]
    fn any_bar_works_in_every_mode() {
        let mut long = Bar::default();
        for t in long.others() {
            long.put(t, false, 99);
        }
        let short = Bar { left: vec![], right: Bar::read("settings,hide") };
        for (bar, media) in [&long, &short, &Bar::default()].into_iter().flat_map(|b| [(b, Playing::Nothing), (b, Playing::Yes), (b, Playing::Paused)]) {
            for mode in MODES {
                for (sw, sh) in [(1600, 2560), (2560, 1600)] {
                    let s = Settings { mode, bar: bar.clone(), media, ..Settings::default() };
                    let (w, h) = window_size(&s, sw, sh, 1.25);
                    let l = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25);
                    let bar: Vec<_> = l.keys.iter().filter(|k| k.zone == Zone::Bar).collect();
                    let has = |a: Action| bar.iter().filter(|k| k.key.action == a).count();
                    for k in &bar {
                        assert!(k.hit.w / 10.8 >= 5.4, "{mode:?} {media:?}: {} is {}", k.key.name, k.hit.w);
                        assert_eq!(has(k.key.action), 1, "{mode:?} {media:?}: {} is there twice", k.key.name);
                    }
                    for c in [Control::Settings, Control::Hide, Control::Mode(Mode::Full)] {
                        assert!(has(Action::Control(c)) == 1 || mode == Mode::Full, "{mode:?} {c:?}");
                    }
                    let plays = has(Action::Key(vk::MEDIA_PLAY)) == 1 && has(Action::Key(vk::MEDIA_NEXT)) == 1;
                    assert!(plays || media == Playing::Nothing, "{mode:?} {media:?}");
                    assert!(l.strip.w > 300.0, "{mode:?} {media:?}: {:?}", l.strip);
                    assert!(l.caption.w >= 0.0);
                }
            }
        }
    }

    #[test]
    fn split_letters_are_within_reach_of_the_thumbs() {
        for width in [1600.0, 2560.0] {
            let s = Settings { mode: Mode::Split, ..Settings::default() };
            let l = Layout::new(&s, false, width, 510.0, 1600.0, 1.25);
            let letters = l.keys.iter().filter(|k| k.zone == Zone::Keys && k.key.char().is_some_and(|c| c.is_ascii_lowercase()));
            for k in letters {
                let from_edge = k.face.center().0.min(width - k.face.center().0) / 10.8;
                assert!(from_edge < 51.0, "{} is {from_edge:.0} mm from the edge", k.key.label);
                assert!(k.hit.w / 10.8 > 7.1, "{} is {:.1} mm wide", k.key.label, k.hit.w / 10.8);
            }
        }
    }

    /// Whoever can type on the full keyboard finds every letter where they expect it.
    #[test]
    fn split_rows_are_offset_like_the_full_keyboard() {
        let build = |mode| {
            let s = Settings { mode, ..Settings::default() }.with(Item::Trackpad, 0);
            Layout::new(&s, false, 1600.0, 510.0, 1600.0, 1.25)
        };
        let (full, split) = (build(Mode::Full), build(Mode::Split));
        // Where the left edge of a key is, in keys, seen from another one.
        let offset = |l: &Layout, a: char, b: char| {
            let find = |c| l.keys.iter().find(|k| k.zone == Zone::Keys && k.key.char() == Some(c)).unwrap().face;
            (find(a).x - find(b).x) / (find(b).w + l.gap)
        };
        for (hand, home) in [("12345qwertasdfgzxcvb", 'f'), ("67890-=yuiop[hjkl;'nm,./", 'j')] {
            for c in hand.chars() {
                let (a, b) = (offset(&full, c, home), offset(&split, c, home));
                assert!((a - b).abs() < 0.06, "{c} is {b:.2} keys from {home}, not {a:.2}");
            }
        }
    }

    #[test]
    fn keys_are_the_same_size_sideways() {
        for mode in MODES {
            for pad in [0, 1] {
                for place in 0..3 {
                    let s = Settings { mode, ..Settings::default() }.with(Item::Trackpad, pad).with(Item::Place, place);
                    let build = |sw, sh| {
                        let (w, h) = window_size(&s, sw, sh, 1.25);
                        Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25)
                    };
                    let (upright, sideways) = (build(1600, 2560), build(2560, 1600));
                    let keys = |l: &Layout| l.keys.iter().filter(|k| k.zone == Zone::Keys).copied().collect::<Vec<_>>();
                    let (a, b) = (keys(&upright), keys(&sideways));
                    assert_eq!(a.len(), b.len());
                    for (i, (k, l)) in a.iter().zip(&b).enumerate() {
                        assert_eq!((k.face.w, k.face.h, k.face.y), (l.face.w, l.face.h, l.face.y), "{mode:?} {}", k.key.label);
                        // And as far from its neighbour, within each half.
                        if i > 0 && a[i - 1].face.y == k.face.y && a[i - 1].left_half == k.left_half {
                            assert_eq!(k.face.x - a[i - 1].face.x, l.face.x - b[i - 1].face.x, "{mode:?} {}", k.key.label);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn sliders_never_break_the_layout() {
        for mode in MODES {
            for (sw, sh) in [(1600, 2560), (2560, 1600)] {
                for item in [Item::Height, Item::Spacing, Item::ThumbReach, Item::Lift, Item::PadSize] {
                    for extreme in [-999, 999] {
                        for place in 0..3 {
                            let s = Settings { mode, ..Settings::default() }.with(item, extreme).with(Item::Place, place);
                            let (w, h) = window_size(&s, sw, sh, 1.25);
                            let l = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25);
                            for k in &l.keys {
                                assert!(k.face.w > 28.0 && k.face.h > 28.0, "{mode:?} {item:?} {extreme}: {} is {:?}", k.key.label, k.face);
                                assert!(k.hit.right() <= l.width && k.hit.bottom() <= l.height);
                            }
                            let p = l.pad.unwrap();
                            assert!(p.surface.w > 150.0 && p.surface.h > 90.0, "{mode:?} {item:?} {extreme}: {:?}", p.surface);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn split_can_navigate_like_the_full_keyboard() {
        let s = Settings { mode: Mode::Split, ..Settings::default() }.with(Item::FunctionRow, 1);
        let l = Layout::new(&s, true, 2560.0, 600.0, 1600.0, 1.25);
        for k in NAV_ROWS.iter().flat_map(|r| r.iter()) {
            assert!(l.keys.iter().any(|p| p.key.action == k.action), "missing {}", k.label);
        }
    }

    #[test]
    fn arrows_form_a_cross() {
        for (mode, nav) in [(Mode::Full, false), (Mode::Full, true), (Mode::Split, true)] {
            let s = Settings { mode, ..Settings::default() };
            let l = Layout::new(&s, nav, 2560.0, 600.0, 1600.0, 1.25);
            let find = |code| l.keys.iter().find(|k| k.key.action == Action::Key(code)).unwrap().face;
            assert_eq!(find(vk::UP).x, find(vk::DOWN).x, "{mode:?}");
            assert!(find(vk::LEFT).x < find(vk::UP).x && find(vk::UP).x < find(vk::RIGHT).x);
        }
    }

    #[test]
    fn copy_never_sends_ctrl_c() {
        for copy in TOOLS.iter().map(|t| &t.1).chain(MINI_LEFT).filter(|k| k.name == "Copy") {
            assert_eq!(copy.action, Action::Chord(&[vk::CONTROL, vk::INSERT]));
        }
    }

    #[test]
    fn every_icon_has_a_name() {
        for k in TOOLS.iter().map(|t| &t.1).chain(NAV_ROWS.iter().flat_map(|r| r.iter())) {
            assert!(!k.name.is_empty(), "{:?}", k.label);
        }
    }

    #[test]
    fn both_keyboards_can_type_everything() {
        let letters = b'A' as u16..=b'Z' as u16;
        let digits = b'0' as u16..=b'9' as u16;
        let basics = [vk::HOME, vk::END, vk::PRIOR, vk::NEXT, vk::DELETE, vk::TAB, vk::ESCAPE, vk::RETURN, vk::SPACE];
        let symbols = [
            vk::OEM_1, vk::OEM_2, vk::OEM_3, vk::OEM_4, vk::OEM_5, vk::OEM_6, vk::OEM_7,
            vk::OEM_MINUS, vk::OEM_PLUS, vk::OEM_COMMA, vk::OEM_PERIOD,
        ];
        let mut mini = sendable(&MINI_ROWS);
        mini.extend(sendable(&[MINI_LEFT]));
        let full = sendable(&FULL_ROWS);
        let mut split = sendable(&SPLIT_LEFT);
        split.extend(sendable(&SPLIT_RIGHT));
        for have in [&full, &mini, &split] {
            for v in letters.clone().chain(digits.clone()).chain(basics).chain(symbols) {
                assert!(have.contains(&Action::Key(v)), "missing vk {v:#x}");
            }
        }
        for v in (vk::F1..=vk::F1 + 11).chain([vk::INSERT, vk::SNAPSHOT, vk::PAUSE, vk::APPS, vk::CAPITAL]) {
            assert!(full.contains(&Action::Key(v)) && split.contains(&Action::Key(v)), "missing vk {v:#x}");
        }
    }

    #[test]
    fn a_tap_on_the_middle_always_gets_that_key() {
        let l = full();
        for (i, k) in l.keys.iter().enumerate() {
            let (x, y) = k.face.center();
            // Even when every other letter looks far more likely.
            let bonus = |ch| if Some(ch) == k.key.char() { 0.0 } else { 1.2 };
            assert_eq!(l.aimed(x, y, &Aim::default(), bonus), Some(Target::Key(i)), "{}", k.key.label);
        }
    }

    #[test]
    fn a_tap_on_the_edge_gets_the_likelier_letter() {
        let l = full();
        let at = |ch| l.keys.iter().position(|k| k.key.char() == Some(ch)).unwrap();
        let edge = l.keys[at(';')].hit.x;
        let y = l.keys[at(';')].face.center().1;
        // Slightly on the semicolon's side, like the "g;ass" that started this.
        let likely = |ch| if ch == 'l' { 0.8 } else { 0.0 };
        assert_eq!(l.aimed(edge + 4.0, y, &Aim::default(), |_| 0.0), Some(Target::Key(at(';'))));
        assert_eq!(l.aimed(edge + 4.0, y, &Aim::default(), likely), Some(Target::Key(at('l'))));
    }
}
