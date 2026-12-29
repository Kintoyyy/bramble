#![windows_subsystem = "windows"]
//! Bramble: a touch keyboard and trackpad that takes the place of the Windows one.
//!
//! The window never takes focus, so whatever you are typing into keeps it.

mod app;
mod dock;
mod helper;
mod input;
mod setup;
mod tray;
mod typing;

use app::{App, Command, REPEAT_MS};
use bramble::layout::{MINI_MAX, MINI_MIN, Mode, window_size};
use bramble::panel;
use bramble::render::Painter;
use bramble::settings::{Item, Settings};
use bramble::theme::Style;
use bramble::wallpaper;
use helper::{Helper, Kind, News, WM_NEWS};
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Recovery::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::{FEEDBACK_TYPE, SetWindowFeedbackSetting};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, s, w};

const CLASS: PCWSTR = w!("BrambleKeyboard");
const PILL_CLASS: PCWSTR = w!("BramblePill");
/// Starting Bramble while it runs sends this, so a taskbar shortcut works as a toggle.
const WM_TOGGLE: u32 = WM_APP + 1;
const WM_RELAYOUT: u32 = WM_APP + 4;
const TIMER_REPEAT: usize = 1;
const TIMER_TAP: usize = 2;
const TIMER_PUT_BACK: usize = 3;
const TIMER_LEAVE: usize = 4;
const TIMER_CAPTION: usize = 5;
/// While hidden: watches for taps on text boxes.
const TIMER_WATCH: usize = 6;
const LEAVE_MS: u32 = 130;
const CAPTION_MS: u32 = 1100;
const WATCH_MS: u32 = 200;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static PILL: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    /// When the keyboard was hidden, and the last input `TIMER_WATCH` has dealt with.
    static HIDDEN_AT: Cell<u32> = const { Cell::new(0) };
    static SEEN_INPUT: Cell<u32> = const { Cell::new(0) };
    /// Where the finger landed on the pill, and whether it has been dragged since.
    static PILL_DRAG: Cell<Option<(i32, i32, bool)>> = const { Cell::new(None) };
}

/// Runs `f` on the app. Windows can call back into us while we are busy; those nested
/// calls get None instead of a second borrow.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }
}

fn repaint(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

// ---- placing the window --------------------------------------------------

/// Puts the keyboard where the current mode wants it and shows it.
fn arrange(hwnd: HWND) {
    let Some((settings, panel, appears)) = with(|a| {
        a.release_all();
        (a.settings, a.panel_open(), !std::mem::replace(&mut a.visible, true))
    }) else {
        return;
    };
    let s = scale(hwnd);
    let monitor = dock::screen(hwnd).rcMonitor;
    let (mut w, mut h) = window_size(&settings, monitor.right - monitor.left, monitor.bottom - monitor.top, s);
    let r = match settings.mode {
        Mode::Full | Mode::Split => dock::reserve(hwnd, h),
        Mode::Mini => {
            if panel {
                (w, h) = (w.max((panel::MIN_SIZE.0 * s) as i32), h.max((panel::MIN_SIZE.1 * s) as i32));
            }
            undock(hwnd);
            let work = dock::screen(hwnd).rcWork;
            let gap = (16.0 * s) as i32;
            let (x, y) = settings.mini_at.unwrap_or((work.right - w - gap, work.bottom - h - gap));
            let x = x.clamp(work.left, (work.right - w).max(work.left));
            let y = y.clamp(work.top, (work.bottom - h).max(work.top));
            RECT { left: x, top: y, right: x + w, bottom: y + h }
        }
    };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    with(|a| {
        a.resize(w, h, s);
        if appears {
            a.enter();
        }
    });
    set_corners(hwnd, settings.mode == Mode::Mini);
    load_wallpaper(hwnd);
    set_backdrop(hwnd);
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_WATCH);
        let _ = KillTimer(Some(hwnd), TIMER_LEAVE);
        let _ = ShowWindow(PILL.get(), SW_HIDE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), r.left, r.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    if settings.mode != Mode::Mini {
        dock::make_room(hwnd, r.top);
    }
    repaint(hwnd);
}

fn undock(hwnd: HWND) {
    dock::release(hwnd);
    unsafe { SetTimer(Some(hwnd), TIMER_PUT_BACK, dock::SETTLE_MS, None) };
}

/// Lets the keys fade out first.
fn hide(hwnd: HWND) {
    let fading = with(|a| {
        a.release_all();
        let now = a.now();
        a.visible && !a.panel_open() && a.fx.leave(now)
    });
    if fading == Some(true) {
        unsafe { SetTimer(Some(hwnd), TIMER_LEAVE, LEAVE_MS, None) };
        repaint(hwnd);
    } else {
        hide_now(hwnd);
    }
}

fn hide_now(hwnd: HWND) {
    let watch = with(|a| {
        a.release_all();
        a.visible = false;
        a.open_panel(false);
        a.fx.clear();
        a.typing.forget();
        a.typing.save();
        a.settings.save();
        a.settings.on(Item::AutoShow)
    });
    undock(hwnd);
    let work = dock::screen(hwnd).rcWork;
    let s = scale(hwnd);
    let (size, gap) = ((52.0 * s) as i32, (14.0 * s) as i32);
    HIDDEN_AT.set(unsafe { GetTickCount() });
    SEEN_INPUT.set(input::last_input());
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_LEAVE);
        let _ = ShowWindow(hwnd, SW_HIDE);
        let (x, y) = (work.right - size - gap, work.bottom - size - gap);
        let _ = SetWindowPos(PILL.get(), Some(HWND_TOPMOST), x, y, size, size, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        if watch == Some(true) {
            SetTimer(Some(hwnd), TIMER_WATCH, WATCH_MS, None);
        }
    }
}

fn toggle(hwnd: HWND) {
    if with(|a| a.visible).unwrap_or(false) { hide(hwnd) } else { arrange(hwnd) }
}

// ---- opening by itself ---------------------------------------------------

/// Someone touched the screen just now, and not to hide the keyboard.
fn just_touched() -> bool {
    let (at, now) = (input::last_input(), unsafe { GetTickCount() });
    input::using_touch() && now.wrapping_sub(at) < 1500 && at.wrapping_sub(HIDDEN_AT.get()) as i32 > 0
}

/// A tap on a box that already has focus changes nothing that Windows would tell us about.
fn watch() {
    let at = input::last_input();
    let settled = unsafe { GetTickCount() }.wrapping_sub(at) > 90;
    if at != SEEN_INPUT.get() && settled {
        SEEN_INPUT.set(at);
        if just_touched() {
            with(|a| a.typing.helper.look());
        }
    }
}

fn news(hwnd: HWND) {
    let mut open = false;
    with(|a| {
        while let Ok(news) = a.typing.helper.news.try_recv() {
            match news {
                News::Spelling { id, known, words } => a.typing.spelled(id, known, words, &a.settings),
                News::Field { kind, tapped, answers_tap } => {
                    if !answers_tap || kind != a.typing.kind {
                        a.typing.forget();
                    }
                    a.typing.kind = kind;
                    let wanted = if answers_tap { tapped } else { just_touched() };
                    open |= wanted && kind != Kind::Nothing && !a.visible && a.settings.on(Item::AutoShow);
                }
            }
        }
    });
    if open {
        arrange(hwnd);
    } else if with(|a| a.visible) == Some(true) {
        repaint(hwnd);
    }
}

// ---- looks ---------------------------------------------------------------

/// The Glass theme needs the wallpaper; the others do not pay for it.
fn load_wallpaper(hwnd: HWND) {
    let wanted = with(|a| a.settings.mode != Mode::Mini && a.painter.theme.style == Style::Frosted && a.wallpaper.is_none());
    if wanted != Some(true) {
        return;
    }
    let mut path = [0u16; 512];
    let m = dock::screen(hwnd).rcMonitor;
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(path.as_mut_ptr().cast()), Default::default());
    }
    let n = path.iter().position(|c| *c == 0).unwrap_or(0);
    let path = String::from_utf16_lossy(&path[..n]);
    let picture = wallpaper::blurred(path.as_ref(), ((m.right - m.left) as u32, (m.bottom - m.top) as u32)).ok();
    with(|a| {
        a.wallpaper = picture;
        a.refresh();
    });
}

fn refresh(hwnd: HWND) {
    let Some(settings) = with(|a| {
        a.refresh();
        a.settings.save();
        a.settings
    }) else {
        return;
    };
    load_wallpaper(hwnd);
    set_backdrop(hwnd);
    set_backdrop(PILL.get());
    setup::apply(&settings, true);
    repaint(hwnd);
    repaint(PILL.get());
}

fn transparency_effects() -> bool {
    let mut on = 1u32;
    let mut size = 4;
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut on).cast()),
            Some(&mut size),
        );
    }
    on != 0
}

fn set_corners(hwnd: HWND, round: bool) {
    let pref = if round { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const pref).cast(), 4);
    }
}

/// What shows behind the window. Docked, the Glass theme draws the blurred wallpaper itself;
/// floating over apps it asks Windows for acrylic. The documented backdrop API turns itself
/// off for windows without focus, which this one never has, so this uses the call the taskbar
/// uses. With "Transparency effects" off in Windows settings acrylic is a solid colour, so
/// then it is plain see-through instead.
fn set_backdrop(hwnd: HWND) {
    let Some((style, drawn)) = with(|a| (a.painter.theme.style, a.wallpaper.is_some() && a.settings.mode != Mode::Mini)) else { return };
    let drawn = drawn && hwnd != PILL.get();
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        /// AABBGGRR
        tint: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        id: u32,
        data: *mut AccentPolicy,
        size: usize,
    }
    const ACCENT_POLICY: u32 = 19;
    const DISABLED: u32 = 0;
    const SEE_THROUGH: u32 = 2;
    const ACRYLIC: u32 = 4;
    type SetAttribute = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;

    let (state, tint) = match style {
        Style::Frosted if drawn => (DISABLED, 0),
        Style::Frosted if transparency_effects() => (ACRYLIC, 0x4020_140D),
        // Nothing softens what is behind, so darken it more to keep the keys readable.
        Style::Frosted => (SEE_THROUGH, 0x7020_140D),
        Style::Clear => (SEE_THROUGH, 0x0100_0000),
        _ => (DISABLED, 0),
    };
    let mut policy = AccentPolicy { state, flags: 2, tint, animation: 0 };
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let f: SetAttribute = std::mem::transmute(f);
        let _ = f(hwnd, &mut Attribute { id: ACCENT_POLICY, data: &mut policy, size: size_of::<AccentPolicy>() });
    }
}

// ---- commands ------------------------------------------------------------

fn run(hwnd: HWND, command: Command) {
    match command {
        Command::Hide => hide(hwnd),
        Command::SetMode(mode) => {
            with(|a| {
                a.settings.mode = mode;
                a.wallpaper = None;
            });
            show_changed(hwnd);
        }
        Command::Arrange => show_changed(hwnd),
        Command::Refresh => refresh(hwnd),
        Command::MoveTo(x, y) => {
            let (x, y) = keep_on_screen(hwnd, x, y);
            with(|a| {
                a.settings.mini_at = Some((x, y));
                a.unsaved = true;
            });
            unsafe {
                let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        Command::Resize(w, h) => resize_mini(hwnd, w, h),
        Command::StartRepeat(delay) => unsafe {
            SetTimer(Some(hwnd), TIMER_REPEAT, delay, None);
        },
    }
}

/// After changes that move keys: lay out, save, and let the keys arrive again.
fn show_changed(hwnd: HWND) {
    refresh(hwnd);
    arrange(hwnd);
    with(|a| a.enter());
}

/// The nearest place where all of the window is on a screen, clear of the taskbar.
fn keep_on_screen(hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
    let mut r = RECT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
        let _ = OffsetRect(&mut r, x - r.left, y - r.top);
        if !GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return (x, y);
        }
    }
    let work = info.rcWork;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    (x.clamp(work.left, (work.right - w).max(work.left)), y.clamp(work.top, (work.bottom - h).max(work.top)))
}

fn resize_mini(hwnd: HWND, w: i32, h: i32) {
    let s = scale(hwnd);
    let dip = |v: i32| (v as f32 / s).round() as i32;
    let size = with(|a| {
        // The trackpad keeps its height, so what is left is for the keys.
        let extra = {
            let with_size = Settings { mini_size: Some(MINI_MIN), ..a.settings };
            window_size(&with_size, i32::MAX, i32::MAX, s).1 - (MINI_MIN.1 as f32 * s) as i32
        };
        let size = (dip(w).clamp(MINI_MIN.0, MINI_MAX.0), dip(h - extra).clamp(MINI_MIN.1, MINI_MAX.1));
        a.settings.mini_size = Some(size);
        a.unsaved = true;
        let m = dock::screen(hwnd).rcMonitor;
        let (w, h) = window_size(&a.settings, m.right - m.left, m.bottom - m.top, s);
        a.fit(w, h, s);
        (w, h)
    });
    if let Some((w, h)) = size {
        unsafe {
            let _ = SetWindowPos(hwnd, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        repaint(hwnd);
    }
}

fn menu(hwnd: HWND) {
    let Some(visible) = with(|a| a.visible) else { return };
    match tray::menu(hwnd, visible) {
        Some(tray::Choice::Toggle) => toggle(hwnd),
        Some(tray::Choice::Settings) => {
            with(|a| a.open_panel(true));
            arrange(hwnd);
        }
        Some(tray::Choice::Elevate) => elevate(hwnd),
        Some(tray::Choice::Exit) => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        None => {}
    }
}

/// Windows drops input sent to administrator windows unless the sender is one too.
fn elevate(hwnd: HWND) {
    let Ok(exe) = std::env::current_exe() else { return };
    let started = unsafe { ShellExecuteW(Some(hwnd), w!("runas"), &HSTRING::from(exe.as_path()), w!("--replace"), None, SW_SHOWNORMAL) };
    if started.0 as usize > 32 {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

// ---- messages ------------------------------------------------------------

fn pointer(hwnd: HWND, msg: u32, wparam: WPARAM) {
    let id = (wparam.0 & 0xFFFF) as u32;
    let mut info = POINTER_INFO::default();
    let mut origin = POINT::default();
    let known = unsafe {
        let _ = ClientToScreen(hwnd, &mut origin);
        GetPointerInfo(id, &mut info).is_ok()
    };
    let (x, y) = (info.ptPixelLocation.x - origin.x, info.ptPixelLocation.y - origin.y);
    let (x, y, time) = (x as f32, y as f32, info.dwTime);
    let command = with(|a| match msg {
        WM_POINTERDOWN if known => a.finger_down(id, x, y, time, info.pointerType == PT_MOUSE),
        WM_POINTERUPDATE if known => a.finger_move(id, x, y, origin.x, origin.y, time),
        WM_POINTERUP => a.finger_up(id, x, y, time, info.pointerFlags.contains(POINTER_FLAG_CANCELED)),
        WM_POINTERCAPTURECHANGED => a.finger_up(id, x, y, time, true),
        _ => None,
    })
    .flatten();
    if let Some(c) = command {
        run(hwnd, c);
    }
    if msg != WM_POINTERUPDATE {
        if with(|a| a.pad_pending()).unwrap_or(false) {
            unsafe { SetTimer(Some(hwnd), TIMER_TAP, 15, None) };
        }
        with(|a| {
            if std::mem::take(&mut a.unsaved) {
                a.settings.save();
            }
            if msg == WM_POINTERDOWN && a.caption.is_some() {
                unsafe { SetTimer(Some(hwnd), TIMER_CAPTION, CAPTION_MS, None) };
            }
        });
    }
    let touching = info.pointerFlags.contains(POINTER_FLAG_INCONTACT);
    if touching || msg != WM_POINTERUPDATE {
        repaint(hwnd);
    }
}

extern "system" fn keyboard_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED => pointer(hwnd, msg, wparam),
            WM_POINTERACTIVATE | WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER if wparam.0 == TIMER_REPEAT => {
                if with(|a| a.repeat()).unwrap_or(false) {
                    SetTimer(Some(hwnd), TIMER_REPEAT, REPEAT_MS, None);
                } else {
                    let _ = KillTimer(Some(hwnd), TIMER_REPEAT);
                }
            }
            WM_TIMER if wparam.0 == TIMER_PUT_BACK => {
                let _ = KillTimer(Some(hwnd), TIMER_PUT_BACK);
                dock::put_back();
            }
            WM_TIMER if wparam.0 == TIMER_LEAVE => hide_now(hwnd),
            WM_TIMER if wparam.0 == TIMER_WATCH => watch(),
            WM_TIMER if wparam.0 == TIMER_CAPTION => {
                let _ = KillTimer(Some(hwnd), TIMER_CAPTION);
                with(|a| a.caption = None);
                repaint(hwnd);
            }
            WM_NEWS => news(hwnd),
            WM_TIMER if wparam.0 == TIMER_TAP => {
                with(|a| a.pad_tick(GetTickCount()));
                if !with(|a| a.pad_pending()).unwrap_or(false) {
                    let _ = KillTimer(Some(hwnd), TIMER_TAP);
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let mut at = RECT::default();
                let _ = GetWindowRect(hwnd, &mut at);
                let m = dock::screen(hwnd).rcMonitor;
                let _ = OffsetRect(&mut at, -m.left, -m.top);
                let failed = with(|a| a.paint(hwnd, at).is_err()).unwrap_or(false);
                let _ = EndPaint(hwnd, &ps);
                if failed {
                    repaint(hwnd);
                }
            }
            WM_ERASEBKGND => return LRESULT(1),
            // Rotating the tablet or changing the scale: let Windows settle, then start over.
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                dock::forget_moved();
                with(|a| a.wallpaper = None);
                let _ = PostMessageW(Some(hwnd), WM_RELAYOUT, WPARAM(0), LPARAM(0));
            }
            dock::WM_APPBAR if wparam.0 as u32 == windows::Win32::UI::Shell::ABN_POSCHANGED => {
                let _ = PostMessageW(Some(hwnd), WM_RELAYOUT, WPARAM(0), LPARAM(0));
            }
            WM_SETTINGCHANGE if wparam.0 as u32 == SPI_SETDESKWALLPAPER.0 => {
                with(|a| a.wallpaper = None);
                load_wallpaper(hwnd);
                repaint(hwnd);
            }
            WM_RELAYOUT => {
                if with(|a| a.visible).unwrap_or(false) {
                    arrange(hwnd);
                } else {
                    hide_now(hwnd);
                }
            }
            WM_TOGGLE => toggle(hwnd),
            tray::WM_TRAY => match lparam.0 as u32 & 0xFFFF {
                WM_LBUTTONUP => toggle(hwnd),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            },
            WM_ENDSESSION if wparam.0 != 0 => {
                with(|a| {
                    a.release_all();
                    a.typing.save();
                    a.settings.save();
                    // Unless Bramble starts again by itself, the next session needs the Windows one.
                    setup::apply(&a.settings, a.settings.on(Item::Autostart));
                });
                dock::release(hwnd);
            }
            WM_DESTROY => {
                with(|a| {
                    a.release_all();
                    a.typing.save();
                    a.settings.save();
                    setup::apply(&a.settings, false);
                });
                tray::remove(hwnd);
                dock::release(hwnd);
                std::thread::sleep(std::time::Duration::from_millis(dock::SETTLE_MS as u64));
                dock::put_back();
                PostQuitMessage(0);
            }
            m if m == TASKBAR_CREATED.get() && m != 0 => {
                dock::forget();
                tray::add(hwnd);
                let _ = PostMessageW(Some(hwnd), WM_RELAYOUT, WPARAM(0), LPARAM(0));
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
    LRESULT(0)
}

/// The little button left behind when the keyboard is hidden. Tap opens, drag moves.
extern "system" fn pill_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
                let mut info = POINTER_INFO::default();
                let mut r = RECT::default();
                if GetPointerInfo((wparam.0 & 0xFFFF) as u32, &mut info).is_err() || GetWindowRect(hwnd, &mut r).is_err() {
                    return LRESULT(0);
                }
                let p = info.ptPixelLocation;
                match (msg, PILL_DRAG.get()) {
                    (WM_POINTERDOWN, _) => PILL_DRAG.set(Some((p.x - r.left, p.y - r.top, false))),
                    (WM_POINTERUPDATE, Some((dx, dy, dragged))) => {
                        let (x, y) = (p.x - dx, p.y - dy);
                        let slop = 10.0 * scale(hwnd);
                        if dragged || ((x - r.left) as f32).hypot((y - r.top) as f32) > slop {
                            PILL_DRAG.set(Some((dx, dy, true)));
                            let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                        }
                    }
                    (WM_POINTERUP, Some((_, _, dragged))) => {
                        PILL_DRAG.set(None);
                        if !dragged && let Ok(keyboard) = FindWindowW(CLASS, None) {
                            arrange(keyboard);
                        }
                    }
                    _ => {}
                }
            }
            WM_POINTERCAPTURECHANGED => PILL_DRAG.set(None),
            // Without its button a hidden Bramble would be out of reach, so all of it goes.
            WM_CLOSE => {
                if let Ok(keyboard) = FindWindowW(CLASS, None) {
                    let _ = PostMessageW(Some(keyboard), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            WM_POINTERACTIVATE | WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let mut r = RECT::default();
                let _ = GetClientRect(hwnd, &mut r);
                with(|a| -> Result<()> {
                    let painter = Painter::new(a.painter.theme)?; // brushes cannot be shared between windows
                    let rt = app::create_target(&painter, hwnd, r.right as u32, r.bottom as u32)?;
                    rt.BeginDraw();
                    painter.paint_pill(&rt, r.right as f32, r.bottom as f32)?;
                    rt.EndDraw(None, None)
                });
                let _ = EndPaint(hwnd, &ps);
            }
            WM_ERASEBKGND => return LRESULT(1),
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
    LRESULT(0)
}

// ---- start-up ------------------------------------------------------------

/// Returns false if Bramble already runs; that one is told to toggle instead.
fn only_instance() -> Result<bool> {
    unsafe {
        let mutex = CreateMutexW(None, true, w!("Local\\BrambleKeyboard"))?; // kept until exit
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return Ok(true);
        }
        if setup::has("--replace") {
            WaitForSingleObject(mutex, 5000);
            return Ok(true);
        }
        if let Ok(running) = FindWindowW(CLASS, None) {
            let _ = PostMessageW(Some(running), WM_TOGGLE, WPARAM(0), LPARAM(0));
        }
        Ok(false)
    }
}

fn create(class: PCWSTR, title: PCWSTR, proc: WNDPROC) -> Result<HWND> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW {
            lpfnWndProc: proc,
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let ex = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let hwnd = CreateWindowExW(ex, class, title, WS_POPUP, 0, 0, 100, 100, None, None, Some(instance), None)?;
        // Windows' own touch ripples and press-and-hold squares only get in the way here.
        let off = BOOL(0);
        for feedback in 1..=11 {
            let _ = SetWindowFeedbackSetting(hwnd, FEEDBACK_TYPE(feedback), 0, 4, Some((&raw const off).cast()));
        }
        // An elevated Bramble still listens to a normal shortcut.
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_TOGGLE, MSGFLT_ALLOW, None);
        Ok(hwnd)
    }
}

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if setup::move_in() || !only_instance()? {
            return Ok(());
        }
        let _ = EnableMouseInPointer(true);
        TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let mut settings = Settings::load();
        if setup::in_charge() && !std::mem::replace(&mut settings.installed, true) {
            settings.save();
        }
        let hwnd = create(CLASS, w!("Bramble Keyboard"), Some(keyboard_proc))?;
        APP.set(Some(App::new(settings, Helper::start(hwnd))?));
        let pill = create(PILL_CLASS, w!("Bramble"), Some(pill_proc))?;
        PILL.set(pill);
        set_corners(pill, true);
        set_backdrop(pill);
        tray::add(hwnd);
        setup::apply(&settings, true);
        if setup::in_charge() {
            // The tablet may have no other keyboard, so Windows brings this one back if it crashes.
            let _ = RegisterApplicationRestart(w!("--startup"), RESTART_NO_PATCH | RESTART_NO_REBOOT);
        }
        if setup::has("--startup") { hide_now(hwnd) } else { arrange(hwnd) }

        let mut msg = MSG::default();
        'run: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                DispatchMessageW(&msg);
            }
            if with(|a| a.visible && a.fx.busy()) == Some(true) {
                // One frame per screen refresh, with input handled in between.
                repaint(hwnd);
                let _ = UpdateWindow(hwnd);
                let _ = DwmFlush();
            } else {
                let _ = WaitMessage();
            }
        }
        // Let go of the GPU while its driver is still loaded.
        drop(APP.take());
    }
    Ok(())
}
