//! Synthetic keyboard and mouse input via SendInput.

use bramble::layout::vk;
use bramble::mods::Mod;
use bramble::trackpad::{Button, Out};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const PRESS: bool = true;
pub const RELEASE: bool = false;

pub fn mod_vk(m: Mod) -> u16 {
    match m {
        Mod::Shift => vk::SHIFT,
        Mod::Ctrl => vk::CONTROL,
        Mod::Alt => vk::MENU,
        Mod::Win => vk::LWIN,
        Mod::Fn => 0,
    }
}

/// Events that reach the OS as one uninterrupted sequence.
#[derive(Default)]
pub struct Batch(Vec<INPUT>);

impl Batch {
    pub fn key(&mut self, code: u16, down: bool) -> &mut Self {
        // Scan codes matter: Remote Desktop and most terminals forward them, not the virtual key.
        let (scan, extended) = match code {
            vk::SNAPSHOT => (0x37, true),
            vk::PAUSE => (0x45, false),
            _ => {
                let raw = unsafe { MapVirtualKeyW(code as u32, MAPVK_VK_TO_VSC_EX) };
                let nav = matches!(code, vk::PRIOR..=vk::DOWN | vk::INSERT | vk::DELETE | vk::LWIN | vk::APPS);
                ((raw & 0xFF) as u16, nav || raw & 0xFF00 == 0xE000)
            }
        };
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        self.0.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: VIRTUAL_KEY(code), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
            },
        });
        self
    }

    pub fn mods(&mut self, changes: Vec<(Mod, bool)>) -> &mut Self {
        for (m, down) in changes {
            self.key(mod_vk(m), down);
        }
        self
    }

    pub fn chord(&mut self, keys: &[u16]) -> &mut Self {
        for k in keys {
            self.key(*k, PRESS);
        }
        for k in keys.iter().rev() {
            self.key(*k, RELEASE);
        }
        self
    }

    fn mouse_event(&mut self, flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) {
        self.0.push(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 },
            },
        });
    }

    /// Puts the pointer at a place on screen. Relative movement would go through Windows'
    /// own pointer speed and "Enhance pointer precision", which makes small moves erratic.
    pub fn pointer_to(&mut self, (x, y): (i32, i32), desktop: RECT) -> &mut Self {
        let scale = |at: i32, from: i32, to: i32| (((at - from) as i64 * 65536 + 32768) / (to - from).max(1) as i64) as i32;
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        self.mouse_event(flags, scale(x, desktop.left, desktop.right), scale(y, desktop.top, desktop.bottom), 0);
        self
    }

    /// Deletes `back` characters and types `text`, whatever the keyboard layout.
    pub fn replace(&mut self, back: usize, text: &str) -> &mut Self {
        for _ in 0..back {
            self.key(vk::BACK, PRESS).key(vk::BACK, RELEASE);
        }
        for unit in text.encode_utf16() {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                self.0.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                    },
                });
            }
        }
        self
    }

    pub fn mouse(&mut self, out: Out) -> &mut Self {
        match out {
            Out::Move(dx, dy) => self.mouse_event(MOUSEEVENTF_MOVE, dx, dy, 0),
            Out::Scroll { vertical, horizontal } => {
                if vertical != 0 {
                    self.mouse_event(MOUSEEVENTF_WHEEL, 0, 0, vertical);
                }
                if horizontal != 0 {
                    self.mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, horizontal);
                }
            }
            Out::Down(Button::Left) => self.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0),
            Out::Up(Button::Left) => self.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0),
            Out::Down(Button::Right) => self.mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0),
            Out::Up(Button::Right) => self.mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0),
        }
        self
    }

    pub fn send(&mut self) {
        if !self.0.is_empty() {
            unsafe { SendInput(&self.0, size_of::<INPUT>() as i32) };
            self.0.clear();
        }
    }
}

pub fn caps_lock_on() -> bool {
    unsafe { GetKeyState(vk::CAPITAL as i32) & 1 != 0 }
}

/// All monitors together.
pub fn desktop() -> RECT {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let (x, y) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
    RECT { left: x, top: y, right: x + m(SM_CXVIRTUALSCREEN), bottom: y + m(SM_CYVIRTUALSCREEN) }
}

pub fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// When anything was last touched, clicked or typed, as a tick count.
pub fn last_input() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut info) };
    info.dwTime
}

/// Windows hides the pointer while someone uses touch.
pub fn using_touch() -> bool {
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut info).is_ok() && info.flags.0 & CURSOR_SHOWING.0 == 0 }
}
