//! Notification-area icon and its menu.

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result, w};

pub const WM_TRAY: u32 = WM_APP + 2;
static YES: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Toggle,
    Settings,
    Pill,
    Elevate,
    Exit,
}

/// Windows' own setting for the taskbar, under Personalization > Colors.
fn light_taskbar() -> bool {
    let (mut light, mut size) = (0u32, 4u32);
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let out = Some((&raw mut light).cast());
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, out, Some(&mut size)) }.is_ok() && light != 0
}

/// A 32x32 keyboard on a transparent background, drawn here to avoid a resource file.
fn icon() -> Result<HICON> {
    let ink = if light_taskbar() { 0xFF1A_1C20 } else { 0xFFFF_FFFF };
    const N: usize = 32;
    let mut pixels = [0u32; N * N];
    for y in 0..N {
        for x in 0..N {
            let body = (1..31).contains(&x) && (7..25).contains(&y);
            let corner = matches!(x, 1 | 30) && matches!(y, 7 | 24);
            let keys = (4..28).contains(&x) && (x % 4 < 2) && matches!(y, 10 | 11 | 14 | 15);
            let space = (9..23).contains(&x) && matches!(y, 19 | 20);
            if body && !corner && !keys && !space {
                pixels[y * N + x] = ink;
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

/// The taskbar may have turned light or dark.
pub fn recolor(hwnd: HWND) {
    let mut d = data(hwnd);
    d.uFlags = NIF_ICON;
    d.hIcon = icon().unwrap_or_default();
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        let _ = DestroyIcon(d.hIcon);
    }
}

/// Windows 11 keeps new icons behind the little arrow. Without the floating button this one is
/// the way in, so it goes beside the clock, unless someone already chose where they want it.
pub fn keep_in_sight() {
    let Some(here) = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()) else { return };
    unsafe {
        let mut icons = HKEY::default();
        let access = KEY_ENUMERATE_SUB_KEYS | KEY_READ;
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Control Panel\NotifyIconSettings"), None, access, &mut icons).is_err() {
            return;
        }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 64], 64u32);
            if RegEnumKeyExW(icons, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let key = PCWSTR(name.as_ptr());
            let (mut path, mut size) = ([0u16; 600], 1200u32);
            let out = Some(path.as_mut_ptr().cast());
            if RegGetValueW(icons, key, w!("ExecutablePath"), RRF_RT_REG_SZ, None, out, Some(&mut size)).is_err() {
                continue;
            }
            let path = String::from_utf16_lossy(&path[..(size as usize / 2).saturating_sub(1)]).to_lowercase();
            let chosen = RegGetValueW(icons, key, w!("IsPromoted"), RRF_RT_REG_DWORD, None, None, None).is_ok();
            if path == here && !chosen {
                let _ = RegSetKeyValueW(icons, key, w!("IsPromoted"), REG_DWORD.0, Some((&raw const YES).cast()), 4);
            }
        }
        let _ = RegCloseKey(icons);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}

/// Shows the menu, at the pointer unless told where, and waits for a choice.
pub fn menu(hwnd: HWND, visible: bool, pill: bool, at: Option<POINT>) -> Option<Choice> {
    let mut choices = Vec::new();
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let mut add = |choice: Choice, text: &str| {
            choices.push(choice);
            let _ = AppendMenuW(menu, MF_STRING, choices.len(), &HSTRING::from(text));
        };
        add(Choice::Toggle, if visible { "Hide keyboard" } else { "Show keyboard" });
        add(Choice::Settings, "Settings");
        add(Choice::Pill, if pill { "Hide floating button" } else { "Show floating button" });
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        if !IsUserAnAdmin().as_bool() {
            add(Choice::Elevate, "Restart as administrator (to type in admin windows)");
        }
        add(Choice::Exit, "Exit");

        let at = at.unwrap_or_else(|| {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            p
        });
        let _ = SetForegroundWindow(hwnd); // otherwise tapping elsewhere would not close it
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, at.x, at.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        crate::dock::focus_top_app(); // the menu took focus; typing must go to an app again
        choices.get((picked.0 as usize).checked_sub(1)?).copied()
    }
}
