//! Puts Bramble in place of the Windows touch keyboard.
//!
//! Starting Bramble.exe from anywhere copies it to a permanent home, adds it to the Start menu
//! and starts that copy, replacing one that is already running. That is also how it updates.
//! `--portable` runs it as it is and touches nothing outside its settings.
//!
//! Everything is per user and can be undone from the General page of the settings.

use bramble::settings::{Item, Settings};
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const TOUCH_KEYBOARD: PCWSTR = w!(r"Software\Microsoft\TabletTip\1.7");

fn home() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Bramble").join("Bramble.exe"))
}

pub fn has(flag: &str) -> bool {
    std::env::args().skip(1).any(|a| a == flag)
}

/// Whether this copy may change how Windows is set up.
pub fn in_charge() -> bool {
    !has("--portable")
}

fn is_home() -> bool {
    let here = std::env::current_exe().and_then(|p| p.canonicalize()).ok();
    here.is_some() && here == home().and_then(|p| p.canonicalize().ok())
}

/// Returns true when the permanent copy has taken over and this one can stop.
pub fn move_in() -> bool {
    if !in_charge() || is_home() || has("--replace") {
        return false;
    }
    match install() {
        Ok(()) => true,
        Err(e) => {
            let text = HSTRING::from(format!(
                "Bramble could not be installed, so it will run from here for now.\n\n{}",
                e.message()
            ));
            unsafe { MessageBoxW(None, &text, w!("Bramble"), MB_OK | MB_ICONWARNING) };
            false
        }
    }
}

fn install() -> Result<()> {
    let home = home().ok_or(E_FAIL)?;
    let here = std::env::current_exe().map_err(|_| E_FAIL)?;
    unsafe {
        // The old version has to let go of its file first.
        if let Ok(old) = FindWindowW(crate::CLASS, None) {
            let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    std::fs::create_dir_all(home.parent().unwrap()).map_err(|_| E_ACCESSDENIED)?;
    let mut copied = Err(E_ACCESSDENIED);
    for _ in 0..40 {
        copied = std::fs::copy(&here, &home).map(|_| ()).map_err(|_| E_ACCESSDENIED);
        if copied.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(125));
    }
    copied?;
    let _ = start_menu(&home); // nice to have
    let started = unsafe {
        ShellExecuteW(None, None, &HSTRING::from(home.as_path()), w!("--replace"), None, SW_SHOWNORMAL)
    };
    if started.0 as usize > 32 { Ok(()) } else { Err(E_FAIL.into()) }
}

fn start_menu(exe: &std::path::Path) -> Result<()> {
    let menu = PathBuf::from(std::env::var_os("APPDATA").ok_or(E_FAIL)?).join(r"Microsoft\Windows\Start Menu\Programs\Bramble.lnk");
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetDescription(w!("Touch keyboard and trackpad"))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(menu.as_path()), true)
    }
}

/// Makes Windows match the settings. `running` is false when Bramble is about to exit, so that
/// the tablet is never left without any keyboard.
pub fn apply(s: &Settings, running: bool) {
    if !in_charge() || !is_home() {
        return;
    }
    if let Some(home) = home() {
        let command = HSTRING::from(format!("\"{}\" --startup", home.display()));
        unsafe {
            if s.on(Item::Autostart) {
                let bytes = (command.len() as u32 + 1) * 2;
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Bramble"), REG_SZ.0, Some(command.as_ptr().cast()), bytes);
            } else {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Bramble"));
            }
        }
    }
    // 1 is Windows' own "When no keyboard attached", 0 is "Never".
    let pops_up = !(running && s.on(Item::Replace)) as u32;
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            TOUCH_KEYBOARD,
            w!("TouchKeyboardTapInvoke"),
            REG_DWORD.0,
            Some((&raw const pops_up).cast()),
            4,
        );
    }
}
