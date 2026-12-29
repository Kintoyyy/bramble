//! Makes the desktop shrink above the keyboard.
//!
//! The keyboard registers as an "app bar" like the taskbar does, so Windows resizes
//! maximized windows by itself. Floating windows it leaves alone, so those that would end up
//! behind the keyboard are moved up here, and put back when the keyboard goes away.

use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

pub const WM_APPBAR: u32 = WM_APP + 3;
/// Never squash a window below this height; let it overlap instead.
const MIN_WINDOW: i32 = 240;

struct Moved {
    window: isize,
    before: RECT,
    after: RECT,
}

thread_local! {
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
    static MOVED: RefCell<Vec<Moved>> = const { RefCell::new(Vec::new()) };
    /// Where floating windows were before docking. Explorer moves some of them on its own,
    /// possibly before `make_room` gets to look.
    static HOMES: RefCell<Vec<(isize, RECT)>> = const { RefCell::new(Vec::new()) };
    /// Windows waiting to be put back once Explorer has settled.
    static RETURNING: RefCell<Vec<Moved>> = const { RefCell::new(Vec::new()) };
}

pub fn screen(hwnd: HWND) -> MONITORINFO {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut info);
    }
    info
}

fn bar(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: WM_APPBAR,
        uEdge: ABE_BOTTOM,
        ..Default::default()
    }
}

/// Reserves `height` pixels at the bottom of the screen and returns where to put the keyboard.
pub fn reserve(hwnd: HWND, height: i32) -> RECT {
    // Docking again before windows went home: they are simply still moved.
    let returning = RETURNING.take();
    MOVED.with_borrow_mut(|m| m.extend(returning));

    let monitor = screen(hwnd).rcMonitor;
    let mut d = bar(hwnd);
    unsafe {
        if !REGISTERED.replace(true) {
            HOMES.set(windows(is_floating_app).into_iter().filter_map(|w| Some((w.0 as isize, frame(w)?))).collect());
            SHAppBarMessage(ABM_NEW, &mut d);
        }
        d.rc = RECT { top: monitor.bottom - height, ..monitor };
        SHAppBarMessage(ABM_QUERYPOS, &mut d); // moves us above the taskbar
        let bottom = d.rc.bottom + hollow_taskbar(d.rc.bottom);
        d.rc.top = bottom - height;
        SHAppBarMessage(ABM_SETPOS, &mut d);
        RECT { bottom, ..d.rc }
    }
}

/// On tablets the taskbar claims more height than it draws; the wallpaper shows through the
/// rest. Returns how many pixels below `top` are free for the keyboard.
fn hollow_taskbar(top: i32) -> i32 {
    unsafe {
        let Ok(bar) = FindWindowW(w!("Shell_TrayWnd"), None) else { return 0 };
        let mut drawn = RECT::default();
        let shaped = GetWindowRgnBox(bar, &mut drawn) != RGN_ERROR;
        let Some(all) = frame(bar).filter(|all| shaped && all.top == top) else { return 0 };
        drawn.top.clamp(0, (all.bottom - all.top) / 2)
    }
}

/// How long Explorer gets to move windows itself before `put_back` has the last word.
pub const SETTLE_MS: u32 = 300;

/// Gives the space back. Call `put_back` after `SETTLE_MS`.
pub fn release(hwnd: HWND) {
    // Decide now, before Explorer shifts anything: only windows nobody touched since go home.
    let mut going = MOVED.take();
    going.retain(|m| frame(HWND(m.window as *mut _)).is_some_and(|now| about_same(now, m.after)));
    RETURNING.with_borrow_mut(|r| r.extend(going));
    if REGISTERED.replace(false) {
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut bar(hwnd)) };
    }
}

/// Explorer restarted and forgot about us.
pub fn forget() {
    REGISTERED.set(false);
}

fn frame(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r).ok()? };
    Some(r)
}

/// Explorer nudges windows by the width of their invisible border; that is not the user moving them.
fn about_same(a: RECT, b: RECT) -> bool {
    let near = |x: i32, y: i32| (x - y).abs() <= 16;
    near(a.left, b.left) && near(a.top, b.top) && near(a.right, b.right) && near(a.bottom, b.bottom)
}

fn place(hwnd: HWND, r: RECT) {
    // Async: a hung app must not freeze the keyboard.
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    unsafe {
        let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
    }
}

/// A normal, visible window of some other program.
fn is_app(hwnd: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        let mut cloaked = 0u32; // on another virtual desktop, or a suspended store app
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        pid != GetCurrentProcessId()
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && cloaked == 0
            && !ex.contains(WS_EX_TOOLWINDOW)
            && !ex.contains(WS_EX_NOACTIVATE)
    }
}

fn is_floating_app(hwnd: HWND) -> bool {
    unsafe {
        let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
        is_app(hwnd) && !IsZoomed(hwnd).as_bool() && style.contains(WS_THICKFRAME)
    }
}

/// Every top-level window that passes `keep`, front to back.
fn windows(keep: fn(HWND) -> bool) -> Vec<HWND> {
    struct Search {
        keep: fn(HWND) -> bool,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, search: LPARAM) -> BOOL {
        let search = unsafe { &mut *(search.0 as *mut Search) };
        if (search.keep)(hwnd) {
            search.found.push(hwnd);
        }
        true.into()
    }
    let mut search = Search { keep, found: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&raw mut search as isize));
    }
    search.found
}

fn class_of(w: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(w, &mut name) } as usize;
    String::from_utf16_lossy(&name[..n])
}

/// Whether the taskbar, or the box with the icons that do not fit on it, has focus.
pub fn on_taskbar() -> bool {
    const TASKBAR: [&str; 4] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"];
    TASKBAR.contains(&&class_of(unsafe { GetForegroundWindow() })[..])
}

/// Whether some program has a menu open.
pub fn in_menu() -> bool {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let open = GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE;
    unsafe { GetGUIThreadInfo(0, &mut info).is_ok() && info.flags.0 & open.0 != 0 }
}

pub fn focus_top_app() {
    // The caption check skips the taskbar and the desktop.
    let has_caption = |w: &HWND| unsafe { WINDOW_STYLE(GetWindowLongPtrW(*w, GWL_STYLE) as u32).contains(WS_CAPTION) };
    if let Some(w) = windows(is_app).into_iter().find(has_caption) {
        unsafe {
            let _ = SetForegroundWindow(w);
        }
    }
}

/// Moves floating windows out from behind a keyboard whose top edge is at `keyboard_top`.
pub fn make_room(hwnd: HWND, keyboard_top: i32) {
    let top = screen(hwnd).rcWork.top;
    for w in windows(is_floating_app) {
        let id = w.0 as isize;
        let Some(now) = frame(w) else { continue };
        // Its real home: from when we first moved it, else from before docking, else here.
        let known = MOVED.with_borrow(|m| m.iter().find(|x| x.window == id).map(|x| x.before));
        let home = HOMES.with_borrow(|h| h.iter().find(|x| x.0 == id).map(|x| x.1));
        let before = known.or(home).unwrap_or(now);
        let height = (before.bottom - before.top).min(keyboard_top - top);
        let in_the_way = now.bottom > keyboard_top || (known.is_none() && before.bottom > keyboard_top);
        if !in_the_way || height < MIN_WINDOW {
            continue;
        }
        let after = RECT { top: keyboard_top - height, bottom: keyboard_top, ..before };
        place(w, after);
        MOVED.with_borrow_mut(|m| {
            m.retain(|x| x.window != id);
            m.push(Moved { window: id, before, after });
        });
    }
}

pub fn put_back() {
    for m in RETURNING.take() {
        let hwnd = HWND(m.window as *mut _);
        if is_floating_app(hwnd) {
            place(hwnd, m.before);
        }
    }
}

/// After a rotation the remembered positions mean nothing.
pub fn forget_moved() {
    MOVED.take();
    RETURNING.take();
    HOMES.take();
}
