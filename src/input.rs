//! Synthetic keyboard and mouse input via SendInput.

use bramble::layout::vk;
use bramble::mods::Mod;
use bramble::trackpad::{Button, Out};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::*;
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
            Out::Down(Button::Middle) => self.mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0),
            Out::Up(Button::Middle) => self.mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0),
            Out::Gesture(_) => {} // the settings say what to do
            Out::Back | Out::Forward => {
                let which = if out == Out::Back { XBUTTON1 } else { XBUTTON2 };
                self.mouse_event(MOUSEEVENTF_XDOWN, 0, 0, which as i32);
                self.mouse_event(MOUSEEVENTF_XUP, 0, 0, which as i32);
            }
        }
        self
    }

    /// Types one character with real keys if the keyboard layout has it. Consoles in a web
    /// page and remote control windows often understand nothing else.
    pub fn character(&mut self, c: char) -> &mut Self {
        let mut units = [0; 2];
        let known = match c {
            '\n' => Some((vk::RETURN, false)),
            '\t' => Some((vk::TAB, false)),
            _ => match (c.encode_utf16(&mut units).len(), unsafe { VkKeyScanW(units[0]) }) {
                // The high byte says what else to hold; more than Shift is not worth the trouble.
                (1, code) if (0..0x200).contains(&code) => Some((code as u16 & 0xFF, code & 0x100 != 0)),
                _ => None,
            },
        };
        match known {
            Some((code, true)) => self.chord(&[vk::SHIFT, code]),
            Some((code, false)) => self.chord(&[code]),
            None => self.replace(0, c.encode_utf8(&mut [0; 4])),
        }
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

/// Makes Windows hide the pointer by touching the screen for a moment. Moving a mouse or the
/// trackpad brings it back, as after any other touch. `at` must be on a window of ours, which
/// has to ignore it.
pub fn touch(at: POINT) {
    let contact = |flags| POINTER_TOUCH_INFO {
        pointerInfo: POINTER_INFO { pointerType: PT_TOUCH, pointerId: 0, ptPixelLocation: at, pointerFlags: flags, ..Default::default() },
        touchFlags: TOUCH_FLAG_NONE,
        touchMask: TOUCH_MASK_CONTACTAREA,
        rcContact: RECT { left: at.x - 1, top: at.y - 1, right: at.x + 1, bottom: at.y + 1 },
        ..Default::default()
    };
    let _ = unsafe {
        InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE)
            .and_then(|_| InjectTouchInput(&[contact(POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT)]))
            .and_then(|_| InjectTouchInput(&[contact(POINTER_FLAG_UP)]))
    };
}
