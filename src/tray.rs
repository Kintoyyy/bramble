//! Notification-area icon and its menu.

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result};

pub const WM_TRAY: u32 = WM_APP + 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Toggle,
    Settings,
    Elevate,
    Exit,
}

/// A 32x32 white keyboard on a transparent background, drawn here to avoid a resource file.
fn icon() -> Result<HICON> {
    const N: usize = 32;
    let mut pixels = [0u32; N * N];
    for y in 0..N {
        for x in 0..N {
            let body = (1..31).contains(&x) && (7..25).contains(&y);
            let corner = matches!(x, 1 | 30) && matches!(y, 7 | 24);
            let keys = (4..28).contains(&x) && (x % 4 < 2) && matches!(y, 10 | 11 | 14 | 15);
            let space = (9..23).contains(&x) && matches!(y, 19 | 20);
            if body && !corner && !keys && !space {
                pixels[y * N + x] = 0xFFFF_FFFF;
            }
        }
    }
    let mask = [0u8; N * N / 8];
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        CreateIcon(Some(instance), N as i32, N as i32, 1, 32, mask.as_ptr(), pixels.as_ptr().cast())
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

pub fn add(hwnd: HWND) {
    let mut d = data(hwnd);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = icon().unwrap_or_default();
    for (to, from) in d.szTip.iter_mut().zip("Bramble keyboard".encode_utf16()) {
        *to = from;
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}

/// Shows the menu at the pointer and waits for a choice.
pub fn menu(hwnd: HWND, visible: bool) -> Option<Choice> {
    let mut choices = Vec::new();
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let mut add = |choice: Choice, text: &str| {
            choices.push(choice);
            let _ = AppendMenuW(menu, MF_STRING, choices.len(), &HSTRING::from(text));
        };
        add(Choice::Toggle, if visible { "Hide keyboard" } else { "Show keyboard" });
        add(Choice::Settings, "Settings");
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        if !IsUserAnAdmin().as_bool() {
            add(Choice::Elevate, "Restart as administrator (to type in admin windows)");
        }
        add(Choice::Exit, "Exit");

        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let _ = SetForegroundWindow(hwnd); // otherwise tapping elsewhere would not close it
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, at.x, at.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        crate::dock::focus_top_app(); // the menu took focus; typing must go to an app again
        choices.get((picked.0 as usize).checked_sub(1)?).copied()
    }
}
