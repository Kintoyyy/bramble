//! Drives a running Bramble with injected touches and checks what arrives in a test window.
//! Usage: cargo run --example e2e -- <bramble.exe> <folder for pictures>
//! "new" as a third argument checks only what came last.
//! It types only while its own window has focus, and stops otherwise.

use bramble::apps::Group;
use bramble::bar::{Bar, BarPage, BarTarget};
use bramble::clips::{Body, Card, ClipPage, ClipTarget, Clips};
use bramble::commands::{CommandPage, CommandTarget, Draft, Saved};
use bramble::editor::{EditTarget, Editor, Knob};
use bramble::gestures::{Does, Gesture, GesturePage};
use bramble::hold::{Popup, others};
use bramble::layout::{Action, Control, Layout, Mode, Playing, Rect, TOOLS, Zone, vk};
use bramble::panel::{Button, Panel, PanelTarget};
use bramble::settings::{Item, Settings, Tab};
use bramble::theme::{ACCENTS, Theme, ThemeId};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

static CLICKS: AtomicI32 = AtomicI32::new(0);
static MENUS: AtomicI32 = AtomicI32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);
static SIDE: AtomicI32 = AtomicI32::new(0);
static MIDDLE: AtomicI32 = AtomicI32::new(0);
/// What the player was asked to do: 1 is pause, 100 is play, 10000 is next.
static PLAYER: AtomicI32 = AtomicI32::new(0);
static FAILED: AtomicI32 = AtomicI32::new(0);

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if wp.0 == 7 => _ = CLICKS.fetch_add(1, Relaxed),
        WM_CONTEXTMENU => _ = MENUS.fetch_add(1, Relaxed),
        WM_MBUTTONUP => _ = MIDDLE.fetch_add(1, Relaxed),
        // 1 is back, 2 is forward.
        WM_XBUTTONUP => _ = SIDE.fetch_add(if wp.0 >> 16 == 1 { 1 } else { 100 }, Relaxed),
        WM_MOUSEWHEEL => _ = WHEEL.fetch_add((wp.0 >> 16) as i16 as i32, Relaxed),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

thread_local! {
    /// Key-down and character messages seen since the last look: (virtual key or char, scan code).
    static KEYS: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    static CHARS: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn pump(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_KEYDOWN || m.message == WM_SYSKEYDOWN {
                KEYS.with_borrow_mut(|k| k.push((m.wParam.0 as u32, (m.lParam.0 >> 16) as u32 & 0x1FF)));
            }
            if m.message == WM_CHAR {
                CHARS.with_borrow_mut(|c| c.push(char::from_u32(m.wParam.0 as u32).unwrap_or('?')));
            }
            unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn check(name: &str, ok: bool, detail: impl std::fmt::Display) {
    println!("{} {name}  [{detail}]", if ok { "PASS" } else { "FAIL" });
    if !ok {
        FAILED.fetch_add(1, Relaxed);
    }
}

/// Fingers currently on the screen. Every frame has to describe all of them.
#[derive(Default)]
struct Touch(Vec<(u32, i32, i32)>);

impl Touch {
    fn frame(&self, changed: u32, flags: POINTER_FLAGS) {
        let all: Vec<_> = self
            .0
            .iter()
            .map(|&(id, x, y)| {
                let mut c = POINTER_TOUCH_INFO::default();
                c.pointerInfo.pointerType = PT_TOUCH;
                c.pointerInfo.pointerId = id;
                c.pointerInfo.ptPixelLocation = POINT { x, y };
                c.pointerInfo.pointerFlags =
                    if id == changed { flags } else { POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT };
                c.rcContact = RECT { left: x - 4, top: y - 4, right: x + 4, bottom: y + 4 };
                c
            })
            .collect();
        if let Err(e) = unsafe { InjectTouchInput(&all) } {
            println!("touch injection failed: {e}");
            FAILED.fetch_add(1, Relaxed);
        }
    }
    fn down(&mut self, id: u32, (x, y): (i32, i32)) {
        self.0.push((id, x, y));
        self.frame(id, POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT);
    }
    fn to(&mut self, id: u32, (x, y): (i32, i32)) {
        self.0.iter_mut().filter(|f| f.0 == id).for_each(|f| *f = (id, x, y));
        self.frame(id, POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT);
    }
    fn up(&mut self, id: u32) {
        self.frame(id, POINTER_FLAG_UP);
        self.0.retain(|f| f.0 != id);
    }
    fn tap(&mut self, at: (i32, i32)) {
        self.down(0, at);
        pump(25);
        self.up(0);
        pump(45);
    }
    fn slide(&mut self, id: u32, from: (i32, i32), to: (i32, i32), steps: i32) {
        for i in 1..=steps {
            self.to(id, (from.0 + (to.0 - from.0) * i / steps, from.1 + (to.1 - from.1) * i / steps));
            pump(8);
        }
    }
}

struct Rig {
    keyboard: HWND,
    window: HWND,
    edit: HWND,
    touch: Touch,
    nav: bool,
    /// How many themes of one's own there are.
    own: usize,
    layout: Layout,
    at: RECT,
    bar: Bar,
    media: Playing,
    /// Where the clipboard goes.
    side: Rect,
}

fn frame(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { _ = GetWindowRect(h, &mut r) };
    r
}
fn work() -> RECT {
    let mut r = RECT::default();
    unsafe { _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut r).cast()), Default::default()) };
    r
}
fn show(r: RECT) -> String {
    format!("{},{} {}x{}", r.left, r.top, r.right - r.left, r.bottom - r.top)
}

impl Rig {
    /// Rebuilds the layout from the real window size after a mode change.
    fn sync(&mut self, mode: Mode, pad: bool) {
        self.at = frame(self.keyboard);
        let scale = unsafe { GetDpiForWindow(self.keyboard) } as f32 / 96.0;
        let (w, h) = ((self.at.right - self.at.left) as f32, (self.at.bottom - self.at.top) as f32);
        let s = Settings { mode, bar: self.bar.clone(), media: self.media, ..Settings::default() }.with(Item::Trackpad, pad as i32);
        let short = unsafe { GetSystemMetrics(SM_CXSCREEN).min(GetSystemMetrics(SM_CYSCREEN)) } as f32;
        self.layout = Layout::new(&s, self.nav, w, h, short, scale);
        self.side = Layout::new(&Settings { clips: true, ..s }, self.nav, w, h, short, scale).side.unwrap();
    }
    /// The same in Full mode, as it is for these programs, with the trackpad switched by hand or
    /// something open in its place.
    fn suit(&mut self, group: Group, pad: Option<bool>, beside: bool) {
        self.sync(Mode::Full, group == Group::Other);
        let s = Settings::default().with(Item::Trackpad, (group == Group::Other) as i32).suited(group);
        let on = pad.unwrap_or(s.on(Item::Trackpad));
        let s = Settings { clips: beside, ..s }.with(Item::Trackpad, on as i32);
        let short = unsafe { GetSystemMetrics(SM_CXSCREEN).min(GetSystemMetrics(SM_CYSCREEN)) } as f32;
        self.layout = Layout::new(&s, self.nav, self.layout.width, self.layout.height, short, self.layout.scale);
    }
    fn panel(&self, tab: Tab) -> Panel {
        Panel::new(tab, self.own, self.layout.width, self.layout.height, self.layout.scale)
    }
    /// Taps something on the settings screen.
    fn choose(&mut self, tab: Tab, what: PanelTarget) {
        let p = self.panel(tab);
        let r = match what {
            PanelTarget::Close => p.close,
            PanelTarget::Tab(t) => p.tabs.iter().find(|(x, _)| *x == t).unwrap().1,
            PanelTarget::Choose(item, i) => p.rows.iter().find(|r| r.item == item).unwrap().choices[i],
            PanelTarget::Flip(item) => p.rows.iter().find(|r| r.item == item).unwrap().switch.unwrap(),
            PanelTarget::Button(b) => p.buttons.iter().find(|(x, _)| *x == b).unwrap().1,
            PanelTarget::Nudge(item, up) => {
                let s = p.rows.iter().find(|r| r.item == item).unwrap().slider.unwrap();
                if up { s.more } else { s.less }
            }
            PanelTarget::UseTheme(i) => Panel::sample(p.themes[i], p.scale),
            PanelTarget::EditTheme(i) => Panel::edit(p.themes[i], p.scale),
            PanelTarget::Slide(_) => unreachable!("sliders are dragged"),
        };
        let mut r = r;
        let scrolls = r.y >= p.body.y;
        if p.scroll.max > 0.0 && scrolls {
            // To the very end or to the very top, whichever shows it.
            let far = r.bottom() > p.body.bottom();
            let (x, y) = self.on_screen(p.body);
            let by = (p.body.h * 0.45) as i32 * if far { -1 } else { 1 };
            for _ in 0..(p.scroll.max / by.abs() as f32).ceil() as i32 {
                self.touch.down(0, (x, y - by / 2));
                self.touch.slide(0, (x, y - by / 2), (x, y + by / 2), 6);
                self.touch.up(0);
                pump(150);
            }
            r.y -= if far { p.scroll.max } else { 0.0 };
        }
        assert!(!scrolls || (r.y >= p.body.y - 1.0 && r.bottom() <= p.body.bottom() + 1.0), "{what:?} is out of sight");
        let at = self.on_screen(r);
        self.touch.tap(at);
        pump(450);
    }
    /// Drags a slider from the middle of its track to a part of it.
    fn drag(&mut self, tab: Tab, item: Item, to: f32) {
        let p = self.panel(tab);
        let rail = Panel::rail(p.rows.iter().find(|r| r.item == item).unwrap().slider.unwrap().track, p.scale);
        let (from, y) = self.on_screen(rail);
        let to = self.at.left + (rail.x + rail.w * to).round() as i32;
        self.touch.down(0, (from, y));
        self.touch.slide(0, (from, y), (to, y), 12);
        self.touch.up(0);
        pump(450);
    }
    /// Taps something on the clipboard page.
    fn clip(&mut self, clips: &Clips, open: Option<u64>, what: ClipTarget) {
        let mut p = ClipPage::new(clips, self.side, self.layout.scale);
        p.open = open;
        p.fit(clips, self.side, self.layout.scale);
        // What is further down has to be scrolled to first.
        if let (None, ClipTarget::Paste(id) | ClipTarget::Pin(id) | ClipTarget::Open(id)) = (open, what)
            && let Some(card) = p.cards.iter().find(|c| c.id == id).filter(|c| c.at.bottom() > p.body.bottom())
        {
            let by = card.at.bottom() - p.body.bottom() + 30.0;
            let (x, y) = self.on_screen(p.body);
            let half = (p.body.h * 0.4) as i32;
            // The first bit only tells a scroll from a tap.
            let meant = (9.0 * p.scale) as i32;
            self.touch.down(0, (x, y + half));
            self.touch.slide(0, (x, y + half), (x, y + half - meant - by as i32), 12);
            for _ in 0..15 {
                self.touch.to(0, (x, y + half - meant - by as i32));
                pump(10);
            }
            self.touch.up(0);
            pump(300);
            p.scroll.at = by.min(p.scroll.max);
        }
        let moved = p.scroll.at;
        let card = |id: u64| {
            let at = p.cards.iter().find(|c| c.id == id).unwrap().at;
            Rect { y: at.y - moved, ..at }
        };
        let r = match (p.header.iter().find(|(t, _)| *t == what), what) {
            (Some((_, r)), _) => *r,
            (_, ClipTarget::Paste(id)) => Card::content(card(id), p.scale),
            (_, ClipTarget::Pin(id)) => Card::pin(card(id), p.scale),
            (_, ClipTarget::Open(id)) => Card::open(card(id), p.scale),
            _ => panic!("{what:?} is not on this page"),
        };
        let at = self.on_screen(r);
        self.touch.tap(at);
        pump(450);
    }
    /// Two fingers from one place to another. Returns how far the wheel turned meanwhile.
    fn two(&mut self, from: (i32, i32), to: (i32, i32), steps: i32) -> i32 {
        let before = WHEEL.load(Relaxed);
        let next = |(x, y): (i32, i32)| (x + 80, y);
        self.touch.down(0, from);
        self.touch.down(1, next(from));
        for i in 1..=steps {
            let at = (from.0 + (to.0 - from.0) * i / steps, from.1 + (to.1 - from.1) * i / steps);
            self.touch.to(0, at);
            self.touch.to(1, next(at));
            pump(8);
        }
        self.touch.up(0);
        self.touch.up(1);
        WHEEL.load(Relaxed) - before
    }

    fn on_screen(&self, r: Rect) -> (i32, i32) {
        let (x, y) = r.center();
        (self.at.left + x as i32, self.at.top + y as i32)
    }
    fn key(&self, label: &str) -> (i32, i32) {
        let named = |k: &&bramble::layout::PlacedKey| if label.is_empty() { k.key.action == Action::Key(vk::SPACE) && k.zone == Zone::Keys } else { k.key.name == label } || (!label.is_empty() && k.zone == Zone::Keys && k.key.label == label);
        let k = self.layout.keys.iter().find(named).unwrap_or_else(|| panic!("no key {label}"));
        self.on_screen(k.face)
    }
    fn control(&self, c: Control) -> (i32, i32) {
        self.on_screen(self.layout.keys.iter().find(|k| k.key.action == Action::Control(c)).unwrap().face)
    }
    fn focused(&self) -> bool {
        unsafe { GetForegroundWindow() == self.window }
    }
    fn tap(&mut self, label: &str) {
        assert!(self.focused(), "test window lost focus, stopping");
        let at = self.key(label);
        self.touch.tap(at);
    }
    fn word(&mut self, keys: &str) {
        for c in keys.chars() {
            if c.is_ascii_uppercase() {
                self.tap("\u{E752}");
            }
            let c = c.to_ascii_lowercase();
            let label = if c == ' ' { String::new() } else { c.to_string() };
            self.tap(&label);
        }
    }
    fn press(&mut self, c: Control) {
        let at = self.control(c);
        self.touch.tap(at);
        pump(550);
    }
    fn text(&self) -> String {
        let mut b = [0u16; 512];
        let n = unsafe { SendMessageW(self.edit, WM_GETTEXT, Some(WPARAM(512)), Some(LPARAM(b.as_mut_ptr() as isize))) };
        String::from_utf16_lossy(&b[..n.0 as usize])
    }
    fn clear(&mut self) {
        pump(40);
        unsafe { _ = SetWindowTextW(self.edit, w!("")) };
    }
    fn expect(&mut self, name: &str, want: &str) {
        pump(80);
        let got = self.text();
        check(name, got == want, format!("{got:?}"));
        self.clear();
    }
    fn picture(&self, folder: &str, name: &str) {
        pump(250);
        screen_picture(folder, name, frame(self.keyboard));
    }
}

fn screen_picture(folder: &str, name: &str, r: RECT) {
    {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bmp.into());
            _ = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = vec![0u8; (w * h * 4) as usize];
            GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            let mut file = Vec::from(*b"BM");
            file.extend((54 + px.len() as u32).to_le_bytes());
            file.extend([0; 4]);
            file.extend(54u32.to_le_bytes());
            file.extend(std::slice::from_raw_parts((&raw const info.bmiHeader).cast::<u8>(), 40));
            file.extend(px);
            _ = std::fs::write(format!("{folder}\\{name}.bmp"), file);
            SelectObject(dc, old);
            _ = DeleteObject(bmp.into());
            _ = DeleteDC(dc);
            ReleaseDC(None, screen);
        }
    }
}

/// Where the lines of an open menu are, without the separators.
/// Which window gets a click at the pointer, to explain one that went missing.
fn under_pointer() -> String {
    unsafe {
        let mut p = POINT::default();
        _ = GetCursorPos(&mut p);
        let w = WindowFromPoint(p);
        let top = GetAncestor(w, GA_ROOT);
        let name = |w| {
            let (mut class, mut title) = ([0u16; 80], [0u16; 80]);
            let (c, t) = (GetClassNameW(w, &mut class), GetWindowTextW(w, &mut title));
            format!("{} {:?}", String::from_utf16_lossy(&class[..c as usize]), String::from_utf16_lossy(&title[..t as usize]))
        };
        let down = windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) < 0;
        format!("pointer at {},{} over {} in {}, {}, left button {}", p.x, p.y, name(w), name(top), show(frame(top)), if down { "down" } else { "up" })
    }
}

fn menu_items() -> Vec<RECT> {
    const MN_GETHMENU: u32 = 0x01E1;
    unsafe {
        let Ok(w) = FindWindowW(w!("#32768"), None) else { return Vec::new() };
        if !IsWindowVisible(w).as_bool() {
            return Vec::new();
        }
        let menu = HMENU(SendMessageW(w, MN_GETHMENU, None, None).0 as _);
        let rect = |i| {
            let mut r = RECT::default();
            (GetMenuItemID(menu, i) != 0 && GetMenuItemRect(None, menu, i as u32, &mut r).is_ok()).then_some(r)
        };
        (0..GetMenuItemCount(Some(menu))).filter_map(rect).collect()
    }
}

fn window() -> Result<(HWND, HWND, HWND, HWND)> {
    unsafe {
        let class = w!("BrambleTest");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: class,
            hbrBackground: HBRUSH(6 as _),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        // Low on the screen on purpose: it has to get out of the keyboard's way.
        let a = work();
        let (w, h) = (900, 700);
        let win = CreateWindowExW(WS_EX_TOPMOST, class, w!("Bramble test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            (a.right - w) / 2, a.bottom - h, w, h, None, None, None, None)?;
        let edit = CreateWindowExW(Default::default(), w!("EDIT"), PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32),
            20, 20, 820, 260, Some(win), None, None, None)?;
        let button = CreateWindowExW(Default::default(), w!("BUTTON"), w!("Click"), WS_CHILD | WS_VISIBLE,
            20, 320, 400, 140, Some(win), Some(HMENU(7 as _)), None, None)?;
        let secret = CreateWindowExW(Default::default(), w!("EDIT"), PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_PASSWORD as u32), 460, 320, 380, 50, Some(win), None, None, None)?;
        Ok((win, edit, button, secret))
    }
}

fn run(exe: &str, out: &str, child: &mut Option<Child>) -> Result<()> {
    unsafe {
        _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        InitializeTouchInjection(10, TOUCH_FEEDBACK_NONE)?;
    }
    println!("mouse present: {}", unsafe { GetSystemMetrics(SM_MOUSEPRESENT) });
    let before = work();
    let (win, edit, button, secret) = window()?;
    pump(300);
    // Windows 11 maximizes new windows on tablets; this test needs a floating one.
    let a = work();
    unsafe {
        _ = ShowWindow(win, SW_RESTORE);
        _ = SetWindowPos(win, None, (a.right - 900) / 2, a.bottom - 700, 900, 700, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    pump(300);
    let home = frame(win);

    // Private settings folder: starts from defaults and leaves the user's alone.
    let data = format!("{out}\\appdata");
    _ = std::fs::remove_dir_all(format!("{data}\\Bramble"));
    let t = Instant::now();
    *child = Some(Command::new(exe).arg("--portable").env("APPDATA", &data).spawn().expect("start bramble"));
    let keyboard = loop {
        pump(20);
        match unsafe { FindWindowW(w!("BrambleKeyboard"), None) } {
            Ok(h) if unsafe { IsWindowVisible(h) }.as_bool() => break h,
            _ if t.elapsed().as_secs() > 10 => panic!("keyboard never appeared"),
            _ => {}
        }
    };
    println!("visible after {} ms", t.elapsed().as_millis());
    pump(700);

    let mut r = Rig { keyboard, window: win, edit, touch: Touch::default(), nav: false, own: 0, bar: Bar::default(), media: Playing::Nothing, side: Rect::default(),
        layout: Layout::new(&Settings::default(), false, 1000.0, 400.0, 1000.0, 1.0), at: before };
    r.sync(Mode::Full, true);
    check("desktop shrinks above the keyboard", work().bottom == r.at.top, format!("was {} now {} keyboard {}", show(before), show(work()), show(r.at)));
    let mut drawn = RECT::default();
    let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None)? };
    unsafe { _ = GetWindowRgnBox(bar, &mut drawn) };
    let taskbar = frame(bar).top + drawn.top;
    check("no gap above the taskbar", r.at.bottom == taskbar, format!("keyboard ends at {}, taskbar starts at {taskbar}", r.at.bottom));
    check("floating window moves out of the way", frame(win).bottom <= r.at.top, format!("{} -> {}", show(home), show(frame(win))));

    // Tap an empty spot to get focus: tapping the text box itself would open Windows' own
    // touch keyboard on top of ours.
    let e = frame(win);
    r.touch.tap((e.right - 60, e.bottom - 60));
    pump(200);
    unsafe { _ = SetFocus(Some(edit)) };
    assert!(r.focused(), "could not focus the test window");
    r.clear();
    if std::env::args().nth(3).as_deref() == Some("new") {
        newest(&mut r, &data, out, button);
        return Ok(());
    }

    // --- every plain key sends exactly its own key code
    let mut wrong = Vec::new();
    let mut tested = 0;
    for i in 0..r.layout.keys.len() {
        let k = r.layout.keys[i];
        let Action::Key(code) = k.key.action else { continue };
        // These would toggle Caps Lock or open a menu.
        if [vk::CAPITAL, vk::APPS].contains(&code) {
            continue;
        }
        assert!(r.focused(), "test window lost focus, stopping");
        KEYS.take();
        CHARS.take();
        r.touch.tap(r.on_screen(k.face));
        // One that is late still counts, and so does one too many.
        let t = Instant::now();
        while KEYS.with_borrow(|k| k.is_empty()) && t.elapsed().as_millis() < 500 {
            pump(5);
        }
        pump(5);
        let got = KEYS.take();
        tested += 1;
        if got.len() != 1 || got[0].0 != code as u32 {
            wrong.push(format!("{:?} sent {code:#x}, arrived {got:x?} char {:?}", k.key.label, CHARS.take()));
        }
    }
    check("every key sends its own code", wrong.is_empty(), format!("{tested} keys; {}", wrong.join("; ")));
    r.clear();

    // --- typing
    r.word("hello world");
    check("typing never steals focus", r.focused(), "");
    r.expect("letters and space", "hello world");
    r.tap("\u{E752}");
    r.word("ab");
    r.expect("Shift applies to one key", "Ab");
    r.tap("\u{E752}");
    r.tap("\u{E752}");
    r.word("ab1");
    r.tap("\u{E752}");
    r.word("c");
    r.expect("double-tap Shift locks", "AB!c");
    let (shift, a, b) = (r.key("\u{E752}"), r.key("a"), r.key("b"));
    r.touch.down(0, shift);
    pump(30);
    for k in [a, b] {
        r.touch.down(1, k);
        pump(30);
        r.touch.up(1);
        pump(30);
    }
    r.touch.up(0);
    pump(60);
    r.word("c");
    r.expect("holding Shift with another finger", "ABc");
    let (space, x) = (r.key(""), r.key("x"));
    r.touch.down(0, a);
    pump(20);
    r.touch.up(0);
    r.touch.down(1, space); // next key lands before the space lifts
    pump(20);
    r.touch.down(2, x);
    pump(20);
    r.touch.up(1);
    r.touch.up(2);
    r.expect("fast rollover keeps the space in order", "a x");
    // Injected contacts expire unless they keep reporting.
    let hold = |r: &mut Rig, at: (i32, i32), ms: i32| {
        r.touch.down(0, at);
        for _ in 0..ms / 30 {
            r.touch.to(0, at);
            pump(30);
        }
    };
    let k = r.key("k"); // has no other characters
    hold(&mut r, k, 750);
    r.touch.up(0);
    pump(60);
    let n = r.text().len();
    r.clear();
    check("holding a key repeats", (5..=16).contains(&n), n);
    let one = r.key("1");
    hold(&mut r, one, 600);
    r.touch.up(0);
    r.expect("holding 1 types what is above it", "!");
    let e = r.key("e");
    let face = r.layout.keys.iter().find(|k| k.zone == Zone::Keys && k.key.label == "e").unwrap();
    let popup = Popup::new(&others(&face.key, false, false), face.face, r.layout.width, r.layout.scale);
    let second = (r.on_screen(popup.cells[1].1).0, e.1);
    r.word("cr");
    hold(&mut r, e, 600);
    r.touch.slide(0, e, second, 8);
    r.picture(out, "live-hold");
    r.touch.up(0);
    r.word("me ");
    r.expect("sliding picks another one", "cr\u{e8}me ");
    hold(&mut r, e, 600);
    r.touch.slide(0, e, (e.0, e.1 + 170), 8);
    r.touch.up(0);
    r.expect("sliding down keeps the letter", "e");
    let (ctrl, at) = (r.key("Ctrl"), r.key("a"));
    r.touch.tap(ctrl);
    KEYS.take();
    hold(&mut r, at, 700);
    r.touch.up(0);
    pump(60);
    let n = KEYS.take().iter().filter(|k| k.0 == 0x41).count();
    check("shortcuts repeat as before", n > 3, n);
    r.clear();

    // --- select, copy, paste
    r.word("one two");
    r.tap("Select");
    for _ in 0..3 {
        r.tap("\u{E76B}");
    }
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(edit, 0x00B0, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    check("Select + arrows highlights", (from, to) == (4, 7), format!("{from}..{to}"));
    let saved_clip = Clipboard::save();
    if saved_clip.is_some() {
        r.tap("Copy");
        r.tap("Fn");
        r.tap("\u{E76C}"); // End
        r.tap("Paste");
        r.tap("Paste");
        r.expect("Copy then Paste", "one twotwotwo");
        clipboard_page(&mut r, &data, out);
    } else {
        println!("SKIP clipboard page (the clipboard holds something that could not be put back)");
        // Leave what the user copied alone: with a button focused these keys do nothing.
        r.clear();
        unsafe { _ = SetFocus(Some(button)) };
        for (name, want) in [("Copy", vec![0x11, 0x2D]), ("Paste", vec![0x10, 0x2D])] {
            pump(60);
            KEYS.take();
            r.tap(name);
            pump(80);
            let got: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
            check(&format!("{name} sends its keys (clipboard in use, not touched)"), got == want, format!("{got:x?}"));
        }
        unsafe { _ = SetFocus(Some(edit)) };
        pump(200);
    }
    if let Some(clip) = saved_clip {
        clip.restore();
    }
    KEYS.take();
    r.tap("Fn");
    r.tap("Del");
    let waited = Instant::now();
    while KEYS.with_borrow(|k| k.len() < 3) && waited.elapsed().as_millis() < 1500 {
        pump(5);
    }
    println!("Fn chord arrived {} ms after the tap ended", waited.elapsed().as_millis());
    let sent: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
    check("Fn+Del sends Ctrl+Alt+End for Remote Desktop", sent == [0x11, 0x12, 0x23], format!("{sent:x?}"));
    r.word("select me please");
    let (e, p) = (frame(edit), r.on_screen(r.layout.pad.unwrap().surface));
    unsafe { _ = SetCursorPos(e.left + 6, e.top + 14) };
    r.tap("Select");
    r.touch.down(0, p);
    r.touch.slide(0, p, (p.0 + 70, p.1), 12);
    r.touch.up(0);
    pump(60);
    r.tap("Select");
    unsafe { SendMessageW(edit, 0x00B0, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    check("Select + trackpad slide highlights", to > from + 2, format!("{from}..{to}"));
    r.clear();
    r.word("abcd");
    let s = r.key("");
    r.touch.down(0, s);
    let left = (s.0 - 75, s.1);
    r.touch.slide(0, s, left, 10);
    r.touch.up(0);
    pump(60);
    r.word("x");
    pump(60);
    let got = r.text();
    check("sliding on Space moves the cursor", got.contains('x') && !got.ends_with('x') && !got.contains(' '), &got);
    r.clear();

    // --- trackpad
    let pad = r.on_screen(r.layout.pad.unwrap().surface);
    let b = frame(button);
    let middle = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    unsafe { _ = SetCursorPos(middle.0 - 60, middle.1) };
    pump(60);
    let mut p0 = POINT::default();
    let mut p1 = POINT::default();
    unsafe { _ = GetCursorPos(&mut p0) };
    r.touch.down(0, pad);
    r.touch.slide(0, pad, (pad.0 + 60, pad.1), 12);
    let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe {
        _ = GetCursorPos(&mut p1);
        _ = GetCursorInfo(&mut c);
    }
    r.touch.up(0);
    check("trackpad moves the pointer", p1.x > p0.x + 20 && (p1.y - p0.y).abs() < 10, format!("{},{} -> {},{}", p0.x, p0.y, p1.x, p1.y));
    check("the pointer is visible while moving", c.flags == CURSOR_SHOWING, format!("flags {}", c.flags.0));
    unsafe { _ = SetCursorPos(middle.0, middle.1) };
    pump(300);
    r.touch.tap(pad);
    pump(300);
    check("trackpad tap clicks", CLICKS.load(Relaxed) == 1, format!("{}; {}", CLICKS.load(Relaxed), under_pointer()));
    let left_button = r.on_screen(r.layout.pad.unwrap().left);
    r.touch.tap(left_button);
    pump(100);
    check("left button clicks", CLICKS.load(Relaxed) == 2, format!("{}; {}", CLICKS.load(Relaxed), under_pointer()));
    if std::env::args().nth(3).as_deref() == Some("clicks") {
        screen_picture(out, "live-clicks", RECT { left: 0, top: 0, right: 1600, bottom: 2560 });
        return Ok(());
    }
    unsafe { _ = SetCursorPos(b.right + 60, middle.1) };
    pump(60);
    r.touch.down(0, pad);
    r.touch.down(1, (pad.0 + 90, pad.1));
    pump(40);
    r.touch.up(0);
    r.touch.up(1);
    pump(150);
    check("two-finger tap right-clicks", MENUS.load(Relaxed) == 1, MENUS.load(Relaxed));
    r.touch.down(0, pad);
    r.touch.down(1, (pad.0 + 90, pad.1));
    for i in 1..=15 {
        r.touch.to(0, (pad.0, pad.1 + i * 6));
        r.touch.to(1, (pad.0 + 90, pad.1 + i * 6));
        pump(8);
    }
    r.touch.up(0);
    r.touch.up(1);
    pump(100);
    check("two fingers scroll", WHEEL.load(Relaxed) > 60, WHEEL.load(Relaxed));
    check("trackpad never steals focus", r.focused(), "");

    // --- the scroll strip, with one finger
    let wheel = r.layout.pad.unwrap().wheel.unwrap();
    let (up, down, track) = (r.on_screen(wheel.up), r.on_screen(wheel.down), r.on_screen(wheel.face));
    let turned = |from: i32| WHEEL.load(Relaxed) - from;
    pump(2500); // the flick before may still be rolling
    let from = WHEEL.load(Relaxed);
    r.touch.tap(down);
    pump(500);
    let first = turned(from);
    r.touch.tap(up);
    pump(500);
    check("the arrows of the scroll strip scroll one notch", (first, turned(from)) == (-120, 0), format!("{first}, then {}", turned(from)));
    let from = WHEEL.load(Relaxed);
    r.touch.down(0, down);
    for _ in 0..100 {
        r.touch.to(0, down);
        pump(8);
    }
    r.picture(out, "live-strip");
    r.touch.up(0);
    pump(80);
    let held = turned(from);
    pump(500);
    check("holding one goes on until it is let go", held < -600 && turned(from) == held, format!("{held}, half a second later {}", turned(from)));
    let from = WHEEL.load(Relaxed);
    r.touch.down(0, track);
    r.touch.slide(0, track, (track.0, track.1 - 100), 40);
    r.touch.up(0);
    pump(400);
    let slow = turned(from);
    r.touch.down(0, track);
    r.touch.slide(0, track, (track.0, track.1 + 130), 6);
    r.touch.up(0);
    pump(60);
    let lifted = turned(from) - slow;
    pump(1500);
    let rolled = turned(from) - slow - lifted;
    check("sliding along it scrolls, and a flick rolls on", slow > 150 && lifted < 0 && rolled < -200, format!("slowly up {slow}, flick down {lifted} and then {rolled}"));
    check("the scroll strip never steals focus", r.focused(), "");

    // --- scrolling: a flick rolls on, a finger stops it, fast fingers get further
    let sideways = (pad.0 - 40, pad.1);
    let slow = r.two(pad, (pad.0, pad.1 + 90), 40);
    let lifted = WHEEL.load(Relaxed);
    pump(800);
    check("slow scrolling hardly rolls on", WHEEL.load(Relaxed) - lifted <= slow, format!("{slow} under the fingers, {} after", WHEEL.load(Relaxed) - lifted));
    let fast = r.two(pad, (pad.0, pad.1 + 90), 7);
    let lifted = WHEEL.load(Relaxed);
    pump(1500);
    let rolled = WHEEL.load(Relaxed) - lifted;
    check("a flick rolls on", rolled > 240, format!("{fast} under the fingers, {rolled} after"));
    check("fast fingers scroll further", fast + rolled > slow * 2, format!("slow {slow}, fast {}", fast + rolled));
    r.two(pad, (pad.0, pad.1 + 90), 7);
    pump(60);
    r.touch.down(0, pad);
    pump(40);
    r.touch.to(0, pad);
    pump(80); // what was sent before still has to arrive
    let held = WHEEL.load(Relaxed);
    for _ in 0..40 {
        r.touch.to(0, pad);
        pump(10);
    }
    r.touch.up(0);
    pump(200);
    check("a finger stops it", WHEEL.load(Relaxed) == held, WHEEL.load(Relaxed) - held);

    // --- two fingers sideways
    CLICKS.store(0, Relaxed);
    let turned = r.two((pad.0 + 60, pad.1), (pad.0 - 100, pad.1 + 6), 14);
    pump(150);
    check("two fingers to the left go back", SIDE.swap(0, Relaxed) == 1 && turned == 0, format!("wheel {turned}"));
    r.two((pad.0 - 100, pad.1), (pad.0 + 60, pad.1 + 6), 14);
    pump(150);
    let side = SIDE.swap(0, Relaxed);
    check("two fingers to the right go forward", side == 100, side);
    r.two(pad, (pad.0 + 14, pad.1 + 90), 25);
    pump(600);
    check("scrolling a bit askew does neither", SIDE.swap(0, Relaxed) == 0 && CLICKS.load(Relaxed) == 0, "");

    // --- the pointer stays visible from swipe to swipe, and leaves after a while
    let visible = || {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        unsafe { GetCursorInfo(&mut c) }.is_ok() && c.flags == CURSOR_SHOWING
    };
    unsafe { _ = SetCursorPos(middle.0, middle.1) };
    pump(80);
    // Looks all the time and remembers the longest time without a pointer.
    let (mut gone, mut longest) = (None, 0);
    let mut look = |ms: u128| {
        let t = Instant::now();
        while t.elapsed().as_millis() < ms {
            gone = if visible() { None } else { gone.or(Some(Instant::now())) };
            longest = longest.max(gone.map_or(0, |g: Instant| g.elapsed().as_millis()));
            pump(1);
        }
        longest
    };
    let mut blink = 0;
    for i in 0..8 {
        let to = (sideways.0 + if i % 2 == 0 { 50 } else { -50 }, sideways.1);
        r.touch.down(0, sideways);
        for step in 1..=12 {
            r.touch.to(0, (sideways.0 + (to.0 - sideways.0) * step / 12, to.1));
            blink = look(8);
        }
        r.touch.up(0);
        blink = blink.max(look(100));
    }
    check("the pointer does not blink between swipes", blink <= 25, format!("never gone for more than {blink} ms; 0.2: about 100"));
    let t = Instant::now();
    pump(2000);
    let still = visible();
    while visible() && t.elapsed().as_millis() < 6000 {
        pump(50);
    }
    check("the pointer hides after three seconds", still && !visible(), format!("after {} ms", t.elapsed().as_millis()));
    check("hiding it clicks nothing", CLICKS.load(Relaxed) == 0 && r.focused(), CLICKS.load(Relaxed));
    r.touch.down(0, sideways);
    r.touch.slide(0, sideways, (sideways.0 + 30, sideways.1), 6);
    let back = visible();
    r.touch.up(0);
    check("and is back with the next swipe", back, "");
    let mut lowest = 0;
    for _ in 0..3 {
        let from = (pad.0, pad.1 - 60);
        r.touch.down(0, from);
        r.touch.slide(0, from, (from.0, from.1 + 120), 12);
        r.touch.up(0);
        pump(40);
        let mut p = POINT::default();
        unsafe { _ = GetCursorPos(&mut p) };
        lowest = lowest.max(p.y);
        if p.y >= r.at.top - 2 {
            break;
        }
    }
    check("the pointer stops at the keyboard", lowest < r.at.top, format!("{lowest}, keyboard starts at {}", r.at.top));
    unsafe { _ = SetCursorPos(middle.0, middle.1) };
    pump(60);

    // --- the pointer is steady
    unsafe { _ = GetCursorPos(&mut p0) };
    r.touch.down(0, pad);
    r.touch.slide(0, pad, (pad.0 + 40, pad.1), 10);
    for _ in 0..30 {
        r.touch.to(0, (pad.0 + 40, pad.1));
        pump(8);
    }
    unsafe { _ = GetCursorPos(&mut p1) };
    r.touch.slide(0, (pad.0 + 40, pad.1), (pad.0 + 44, pad.1 + 8), 3); // the finger rolls off
    r.touch.up(0);
    pump(60);
    let mut p2 = POINT::default();
    unsafe { _ = GetCursorPos(&mut p2) };
    check("lifting the finger leaves the pointer alone", (p2.x - p1.x).abs() <= 1 && (p2.y - p1.y).abs() <= 1, format!("{},{} -> {},{}", p1.x, p1.y, p2.x, p2.y));

    // --- fixing typos
    unsafe { _ = SetFocus(Some(edit)) };
    pump(400);
    r.clear();
    for (typed, want) in [("teh ", "the "), ("g;ass ", "glass "), ("keyvoard ", "keyboard "), ("automaticly ", "automatically "), ("transparemt ", "transparent "), ("Serber, ", "Server, "), ("hello ", "hello "), ("nginx ", "nginx "), ("/etx ", "/etx ")] {
        r.word(typed);
        r.expect(&format!("typing {typed:?}"), want);
        pump(120);
    }
    let mut waits = Vec::new();
    for _ in 0..8 {
        r.word("hello");
        let space = r.key("");
        KEYS.take();
        let t = Instant::now();
        r.touch.down(0, space);
        pump(1);
        r.touch.up(0); // space types on release
        while KEYS.with_borrow(|k| k.is_empty()) && t.elapsed().as_millis() < 300 {
            pump(1);
        }
        waits.push(t.elapsed().as_secs_f32() * 1000.0);
        pump(60);
    }
    waits.sort_by(f32::total_cmp);
    check("a space after a correct word does not wait", waits[4] < 35.0, format!("middle {:.0} ms, slowest {:.0} ms", waits[4], waits[7]));
    r.clear();
    r.word("teh ");
    r.tap("\u{E750}");
    r.expect("Backspace undoes a correction", "teh");
    pump(120);
    r.word("teh ");
    r.expect("and it is not corrected again", "teh ");
    pump(120);
    r.word("wprd");
    unsafe { SendMessageW(edit, 0x00B1, Some(WPARAM(0)), Some(LPARAM(0))) }; // the cursor jumps away
    r.word(" ");
    r.expect("nothing is replaced once the cursor moved", " wprd");
    pump(120);
    r.word("keyb");
    pump(250);
    r.picture(out, "live-suggestions");
    let slot = r.on_screen(r.layout.strip.slice(1, 3));
    r.touch.tap(slot);
    pump(250);
    let got = r.text();
    check("tapping a suggestion completes the word", got.starts_with("keyboard") && got.ends_with(' '), format!("{got:?}"));
    r.clear();
    unsafe { _ = SetFocus(Some(secret)) };
    pump(400);
    r.word("teh wprd ");
    pump(100);
    let mut b = [0u16; 64];
    let n = unsafe { SendMessageW(secret, WM_GETTEXT, Some(WPARAM(64)), Some(LPARAM(b.as_mut_ptr() as isize))) };
    let got = String::from_utf16_lossy(&b[..n.0 as usize]);
    check("password boxes are left alone", got == "teh wprd ", format!("{got:?}"));
    unsafe { _ = SetFocus(Some(edit)) };
    pump(400);

    // --- speed
    let mut delays = Vec::new();
    let at = r.key("k");
    for _ in 0..20 {
        KEYS.take();
        let t = Instant::now();
        r.touch.down(0, at);
        while KEYS.with_borrow(|k| k.is_empty()) && t.elapsed().as_millis() < 300 {
            pump(1);
            r.touch.to(0, at); // a real finger reports all the time
        }
        delays.push(t.elapsed().as_secs_f32() * 1000.0);
        r.touch.up(0);
        pump(60);
    }
    delays.sort_by(f32::total_cmp);
    check("keys arrive quickly while animating", delays[10] < 30.0, format!("middle {:.0} ms, slowest {:.0} ms", delays[10], delays[19]));
    r.clear();
    pump(900);
    let busy = || {
        let mut t = [FILETIME::default(); 4];
        let [a, b, k, u] = &mut t;
        let process = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(child.as_ref().unwrap()));
        unsafe { _ = windows::Win32::System::Threading::GetProcessTimes(process, a, b, k, u) };
        (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f32 / 10_000.0
    };
    let from = busy();
    pump(1500);
    check("uses no processor time while idle", busy() - from < 30.0, format!("{:.0} ms in 1.5 s", busy() - from));

    // --- navigation page
    r.press(Control::Navigate);
    r.nav = true;
    r.sync(Mode::Full, true);
    r.picture(out, "live-navigate");
    for (name, want) in [("Next item", vec![0x09]), ("Previous item", vec![0x10, 0x09]), ("Up", vec![0x26]), ("Page down", vec![0x22]), ("Back", vec![0x12, 0x25]), ("Address bar", vec![0x11, 0x4C])] {
        unsafe { _ = SetFocus(Some(edit)) };
        KEYS.take();
        r.tap(name);
        pump(80);
        let got: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
        check(&format!("Navigate: {name}"), got == want, format!("{got:x?}"));
    }
    r.press(Control::Navigate);
    r.nav = false;
    r.clear();
    r.sync(Mode::Full, true);

    // --- settings and themes
    r.press(Control::Settings);
    r.picture(out, "live-settings");
    let saved = || std::fs::read_to_string(format!("{data}\\Bramble\\settings.txt")).unwrap_or_default();
    let has = |line: &str| saved().lines().any(|l| l == line);
    let mut wrong = Vec::new();
    for (i, id) in ThemeId::ALL.into_iter().enumerate() {
        let name = id.name().to_lowercase();
        r.choose(Tab::Themes, PanelTarget::UseTheme(i));
        if !has(&format!("theme={name}")) {
            wrong.push(id.name());
        }
        // The others look the same as drawn by the snapshot example.
        if Theme::new(id, ACCENTS[0]).style.glassy() {
            r.choose(Tab::Themes, PanelTarget::Close);
            r.picture(out, &format!("live-{name}"));
            r.press(Control::Settings);
        }
    }
    check("every theme can be chosen", wrong.is_empty(), format!("{} themes; not: {wrong:?}", ThemeId::ALL.len()));
    r.choose(Tab::Themes, PanelTarget::UseTheme(ThemeId::Midnight as usize));
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Look));
    r.choose(Tab::Look, PanelTarget::Choose(Item::Accent, 4));
    let (picked, kept) = (has("accent_from_theme=no"), has("theme=midnight"));
    r.picture(out, "live-midnight-pink");
    r.choose(Tab::Look, PanelTarget::Choose(Item::Accent, 0));
    r.choose(Tab::Look, PanelTarget::Tab(Tab::Themes));
    check("another accent can be picked for a theme", picked && kept, "");
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::About));
    r.picture(out, "live-about");
    let text = r.on_screen(r.panel(Tab::About).body);
    for _ in 0..3 {
        r.touch.down(0, (text.0, text.1 + 150));
        r.touch.slide(0, (text.0, text.1 + 150), (text.0, text.1 - 150), 6);
        r.touch.up(0);
        pump(400);
    }
    r.picture(out, "live-about-scrolled");
    let differs = std::fs::read(format!("{out}\\live-about.bmp")).ok() != std::fs::read(format!("{out}\\live-about-scrolled.bmp")).ok();
    check("license and credits scroll", differs, "");
    r.choose(Tab::About, PanelTarget::Tab(Tab::Themes));
    r.choose(Tab::Themes, PanelTarget::UseTheme(0));

    // --- a theme of one's own
    r.choose(Tab::Themes, PanelTarget::EditTheme(1));
    let recipe = Theme::new(ThemeId::Light, ACCENTS[0]).recipe();
    let e = Editor::new("Light 2".into(), recipe, false, r.layout.width, r.layout.height, r.layout.scale);
    let hue = e.knobs.iter().find(|(k, ..)| *k == Knob::Hue).unwrap().2;
    let strength = e.knobs.iter().find(|(k, ..)| *k == Knob::Saturation).unwrap().2;
    for (track, to) in [(hue, 0.55), (strength, 0.3)] {
        let (from, y) = r.on_screen(track);
        let to = r.at.left + (track.x + track.w * to) as i32;
        r.touch.down(0, (from, y));
        r.touch.slide(0, (from, y), (to, y), 12);
        r.touch.up(0);
        pump(200);
    }
    r.picture(out, "live-editor");
    let save = r.on_screen(e.buttons.iter().find(|(t, _)| *t == EditTarget::Save).unwrap().1);
    r.touch.tap(save);
    pump(500);
    r.own = 1;
    let files = std::fs::read_dir(format!("{data}\\Bramble\\themes")).map(|d| d.count()).unwrap_or(0);
    check("a theme can be made and is used", files == 1 && saved().contains("own_theme="), format!("{files} files; {:?}", saved().lines().find(|l| l.starts_with("own"))));
    r.picture(out, "live-own-theme");
    r.choose(Tab::Themes, PanelTarget::EditTheme(ThemeId::ALL.len()));
    let e = Editor::new("x".into(), recipe, true, r.layout.width, r.layout.height, r.layout.scale);
    let delete = r.on_screen(e.buttons.iter().find(|(t, _)| *t == EditTarget::Delete).unwrap().1);
    r.touch.tap(delete);
    pump(500);
    r.own = 0;
    let files = std::fs::read_dir(format!("{data}\\Bramble\\themes")).map(|d| d.count()).unwrap_or(9);
    check("and deleted again", files == 0 && !saved().contains("own_theme="), files);

    // --- sliders and switches
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Trackpad));
    r.drag(Tab::Trackpad, Item::PointerSpeed, 1.0);
    check("dragging a slider to its end", has("pointer_speed=300"), saved().lines().find(|l| l.starts_with("pointer_speed")).unwrap_or(""));
    r.choose(Tab::Trackpad, PanelTarget::Nudge(Item::PointerSpeed, false));
    check("minus takes one step", has("pointer_speed=295"), "");
    r.picture(out, "live-sliders");
    r.choose(Tab::Trackpad, PanelTarget::Flip(Item::PadAway));
    check("switches switch", has("hide_trackpad_in_text=on"), "");
    r.choose(Tab::Trackpad, PanelTarget::Tab(Tab::Keys));
    let was = r.at;
    r.drag(Tab::Keys, Item::Height, 0.6);
    r.sync(Mode::Full, true);
    check("a larger keyboard takes more room", r.at.top < was.top && work().bottom == r.at.top, format!("{} -> {}", show(was), show(r.at)));
    r.drag(Tab::Keys, Item::Height, 0.334);
    r.sync(Mode::Full, true);
    check("settings are saved", has("theme=modern") && has("height=100"), saved().lines().find(|l| l.starts_with("height")).unwrap_or(""));
    r.choose(Tab::Keys, PanelTarget::Close);

    // --- the action bar
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Keys));
    r.choose(Tab::Keys, PanelTarget::Button(Button::Bar));
    let tool = |name: &str| TOOLS.iter().position(|t| t.0 == name).unwrap() as u8;
    let place = |r: &Rig, bar: &Bar, what: BarTarget| {
        let p = BarPage::new(Group::Other, bar, r.layout.width, r.layout.height, r.layout.scale);
        r.on_screen(match what {
            BarTarget::Done => p.done,
            BarTarget::Reset => p.reset,
            BarTarget::Tool(t) => p.tiles().find(|x| x.0 == t).unwrap().1,
            BarTarget::Group(g) => p.groups.iter().find(|x| x.0 == g).unwrap().1,
        })
    };
    let mut bar = Bar::default();
    for name in ["save", "emoji", "hide"] {
        let at = place(&r, &bar, BarTarget::Tool(tool(name)));
        r.touch.tap(at);
        pump(200);
        match name {
            "save" => _ = bar.put(tool(name), false, 99),
            "emoji" => bar.take(tool(name)),
            _ => {} // always stays
        }
    }
    let (from, to) = (place(&r, &bar, BarTarget::Tool(tool("save"))), place(&r, &bar, BarTarget::Tool(tool("select"))));
    r.touch.down(0, from);
    r.touch.slide(0, from, (to.0 - 12, to.1), 20);
    r.picture(out, "live-bar");
    r.touch.up(0);
    pump(300);
    bar.put(tool("save"), false, 0);
    let want = format!("bar_left={}", Bar::write(&bar.left));
    check("buttons can be added, removed and moved", has(&want), saved().lines().find(|l| l.starts_with("bar_left")).unwrap_or("not saved"));
    let done = place(&r, &bar, BarTarget::Done);
    r.touch.tap(done);
    pump(600);
    unsafe { _ = SetFocus(Some(edit)) };
    r.bar = bar.clone();
    r.sync(Mode::Full, true);
    KEYS.take();
    r.tap("Save");
    pump(100);
    let got: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
    check("a new button works", got == [0x11, 0x53], format!("{got:x?}"));

    // --- buttons for whatever is playing
    // A real one would get the taps, and somebody may be listening to it.
    if somebody_plays() {
        println!("SKIP media buttons (something else is playing)");
    } else {
        let player = Player::new(win)?;
        player.play("Night Drive", "The Lanterns")?;
        let shown = Instant::now();
        pump(1500);
        r.media = Playing::Yes;
        r.sync(Mode::Full, true);
        r.picture(out, "live-media");
        let events = |want: i32| {
            let t = Instant::now();
            while PLAYER.load(Relaxed) != want && t.elapsed().as_millis() < 1500 {
                pump(10);
            }
            PLAYER.load(Relaxed)
        };
        r.tap("Pause");
        let one = events(1);
        player.set(MediaPlaybackStatus::Paused)?;
        pump(500);
        r.media = Playing::Paused;
        r.sync(Mode::Full, true);
        r.picture(out, "live-media-paused");
        r.tap("Play");
        let two = events(101);
        player.set(MediaPlaybackStatus::Playing)?;
        pump(500);
        r.media = Playing::Yes;
        r.sync(Mode::Full, true);
        r.tap("Next");
        let three = events(10101);
        check("music can be paused, played and skipped", (one, two, three) == (1, 101, 10101), format!("{one}, {two}, {three}; {:.1} s", shown.elapsed().as_secs_f32()));
        let gone = r.key("Pause");
        player.set(MediaPlaybackStatus::Closed)?;
        drop(player);
        pump(900);
        r.media = Playing::Nothing;
        r.sync(Mode::Full, true);
        KEYS.take();
        r.touch.tap(gone);
        r.tap("Undo");
        pump(100);
        let got: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
        check("the buttons go when the music ends", got == [0x11, 0x5A], format!("{got:x?}"));
    }
    r.clear();
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Keys));
    r.choose(Tab::Keys, PanelTarget::Button(Button::Bar));
    for what in [BarTarget::Reset, BarTarget::Done] {
        let at = place(&r, &r.bar, what);
        r.touch.tap(at);
        pump(500);
    }
    r.bar = Bar::default();
    r.sync(Mode::Full, true);
    check("the bar can be reset", !saved().contains("bar_left"), "");

    // --- the trackpad makes way for text boxes
    unsafe { _ = SetFocus(Some(button)) };
    pump(900);
    r.sync(Mode::Full, true);
    let with_pad = r.key("k");
    unsafe { _ = SetFocus(Some(edit)) };
    pump(1100);
    r.sync(Mode::Full, false);
    r.clear();
    r.word("wide keys");
    r.expect("the trackpad makes way for a text box", "wide keys");
    r.picture(out, "live-pad-away");
    r.press(Control::Trackpad);
    r.sync(Mode::Full, true);
    r.word("both");
    r.expect("its button brings it back", "both");
    unsafe { _ = SetFocus(Some(button)) };
    pump(1100);
    r.sync(Mode::Full, true);
    KEYS.take();
    r.touch.tap(with_pad);
    pump(80);
    let got: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
    check("it is there again after the text box", got == [0x4B], format!("{got:x?}"));
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Trackpad));
    r.choose(Tab::Trackpad, PanelTarget::Flip(Item::PadAway));
    r.choose(Tab::Trackpad, PanelTarget::Close);

    newest(&mut r, &data, out, button);

    // --- modes
    unsafe { _ = SetFocus(Some(edit)) }; // the clicks above moved it to the button
    r.press(Control::Trackpad);
    r.sync(Mode::Full, false);
    r.word("hi");
    r.expect("typing with the trackpad folded", "hi");
    r.press(Control::Mode(Mode::Split));
    r.sync(Mode::Split, false);
    r.press(Control::Trackpad);
    r.sync(Mode::Split, true);
    r.word("split ok");
    r.expect("typing in split mode", "split ok");
    r.picture(out, "live-split");
    // The clipboard takes the place of the trackpad for a while, and the keys stay.
    let newest = clips_of("beside").1;
    if let Some(own) = Clipboard::save() {
        Clipboard(Some("beside".encode_utf16().collect())).restore();
        pump(400);
        r.press(Control::Clipboard);
        r.word("a ");
        r.picture(out, "live-split-clipboard");
        r.clip(&clips_of("beside").0, None, ClipTarget::Paste(newest));
        pump(300);
        r.word(" b");
        r.expect("the clipboard and the split keys work side by side", "a beside b");
        own.restore();
        pump(300);
    } else {
        println!("SKIP pasting in split mode (the clipboard holds something that could not be put back)");
    }
    // The test window has moved since, to make room for a larger keyboard.
    let b = frame(button);
    let middle = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    let clicks = CLICKS.load(Relaxed);
    unsafe { _ = SetCursorPos(middle.0, middle.1) };
    r.press(Control::Clipboard);
    r.press(Control::Trackpad);
    let left_button = r.on_screen(r.layout.pad.unwrap().left);
    r.touch.tap(left_button);
    pump(200);
    check("the trackpad button brings the trackpad back", CLICKS.load(Relaxed) == clicks + 1, format!("{}; {}", CLICKS.load(Relaxed) - clicks, under_pointer()));
    unsafe { _ = SetFocus(Some(edit)) };
    r.press(Control::Clipboard);
    r.press(Control::Clipboard);
    let clicks = CLICKS.load(Relaxed);
    unsafe { _ = SetCursorPos(middle.0, middle.1) };
    r.touch.tap(left_button);
    pump(200);
    check("the clipboard's own button does so too", CLICKS.load(Relaxed) == clicks + 1, format!("{}; {}", CLICKS.load(Relaxed) - clicks, under_pointer()));
    unsafe { _ = SetFocus(Some(edit)) };
    pump(200);
    r.press(Control::Mode(Mode::Mini));
    pump(400);
    r.sync(Mode::Mini, true);
    check("mini gives the desktop back", work() == before, show(work()));
    check("floating window goes back home", frame(win) == home, show(frame(win)));
    r.picture(out, "live-mini");
    let grip = r.on_screen(r.layout.grip.unwrap());
    let was = r.at;
    r.touch.down(0, grip);
    r.touch.slide(0, grip, (grip.0 - 200, 300), 15);
    r.touch.up(0);
    pump(200);
    r.sync(Mode::Mini, true);
    check("mini can be dragged", r.at.left < was.left - 150 && r.at.top < was.top - 200, format!("{} -> {}", show(was), show(r.at)));
    r.word("mini");
    r.tap("Fn");
    r.word("q");
    r.tap("Fn");
    r.word("u");
    r.expect("typing in mini mode, symbols with Fn", "mini`|");
    let corner = r.on_screen(r.layout.resize.unwrap());
    let was = r.at;
    r.touch.down(0, corner);
    r.touch.slide(0, corner, (corner.0 + 200, corner.1 + 120), 20);
    r.touch.up(0);
    pump(200);
    r.sync(Mode::Mini, true);
    let grown = (r.at.right - was.right, r.at.bottom - was.bottom);
    check("mini can be resized", (190..=210).contains(&grown.0) && (110..=130).contains(&grown.1) && (r.at.left, r.at.top) == (was.left, was.top), format!("{} -> {}", show(was), show(r.at)));
    r.word("big");
    r.expect("typing after resizing", "big");
    r.picture(out, "live-mini-large");

    r.press(Control::Hide);
    let pill = unsafe { FindWindowW(w!("BramblePill"), None)? };
    let hidden = unsafe { !IsWindowVisible(keyboard).as_bool() && IsWindowVisible(pill).as_bool() };
    check("hiding leaves the small button", hidden, show(frame(pill)));
    let p = frame(pill);
    r.touch.tap(((p.left + p.right) / 2, (p.top + p.bottom) / 2));
    pump(300);
    check("tapping it brings the keyboard back", unsafe { IsWindowVisible(keyboard).as_bool() }, "");
    // Holding it brings up a menu, where it can be hidden too.
    let shows = |w: HWND| unsafe { IsWindowVisible(w).as_bool() };
    r.press(Control::Hide);
    let p = frame(pill);
    let at = ((p.left + p.right) / 2, (p.top + p.bottom) / 2);
    hold(&mut r, at, 750);
    r.touch.up(0);
    pump(200);
    let items = menu_items();
    check("holding it opens a menu", items.len() >= 4 && !shows(keyboard), format!("{} items", items.len()));
    screen_picture(out, "live-menu", RECT { left: p.left - 420, top: p.top - 330, right: p.right, bottom: p.bottom });
    if let Some(third) = items.get(2) {
        r.touch.tap(((third.left + third.right) / 2, (third.top + third.bottom) / 2));
    }
    pump(400);
    check("and there it can be hidden", !shows(pill) && !shows(keyboard) && has("round_button=off"), format!("menu closed: {}", menu_items().is_empty()));
    let tray = |what: u32| unsafe { _ = PostMessageW(Some(keyboard), WM_APP + 2, WPARAM(1), LPARAM(what as isize)) };
    tray(WM_LBUTTONUP);
    pump(400);
    let opened = shows(keyboard);
    // Opened on purpose, so it stays when something else is tapped.
    let b = frame(button);
    r.touch.tap(((b.left + b.right) / 2, (b.top + b.bottom) / 2));
    pump(1200);
    check("the taskbar icon opens it, and then it stays", opened && shows(keyboard), "");
    tray(WM_LBUTTONUP);
    pump(1700);
    check("the taskbar icon hides it again, all of it", !shows(keyboard) && !shows(pill), "");
    let e = frame(edit);
    r.touch.tap(((e.left + e.right) / 2, (e.top + e.bottom) / 2));
    pump(900);
    let opened = shows(keyboard);
    pump(1200);
    let stayed = shows(keyboard);
    r.sync(Mode::Mini, true);
    r.word("ok");
    pump(100);
    let typed = r.text();
    pump(600);
    let used = shows(keyboard);
    check("without the button a text box still opens it", opened && stayed && used && typed.contains("ok"), format!("{opened} {stayed} {used} {typed:?}"));
    r.clear();
    let b = frame(button);
    r.touch.tap(((b.left + b.right) / 2, (b.top + b.bottom) / 2));
    let t = Instant::now();
    while shows(keyboard) && t.elapsed().as_millis() < 2500 {
        pump(10);
    }
    check("tapping something else closes it again", !shows(keyboard), format!("after {} ms", t.elapsed().as_millis()));
    pump(1700);
    tray(WM_LBUTTONUP);
    pump(500);
    r.sync(Mode::Mini, true);
    unsafe { _ = SetFocus(Some(edit)) };
    pump(300);

    r.press(Control::Hide);
    pump(1700);
    check("it stays hidden by itself", unsafe { !IsWindowVisible(keyboard).as_bool() }, "");
    let e = frame(edit);
    r.touch.tap(((e.left + e.right) / 2, (e.top + e.bottom) / 2));
    let t = Instant::now();
    while unsafe { !IsWindowVisible(keyboard).as_bool() } && t.elapsed().as_millis() < 2500 {
        pump(10);
    }
    check("tapping a text box opens it", unsafe { IsWindowVisible(keyboard).as_bool() }, format!("after {} ms", t.elapsed().as_millis()));
    pump(500);
    r.sync(Mode::Mini, true);
    r.press(Control::Mode(Mode::Full));
    check("docks again", work().bottom < before.bottom, show(work()));

    unsafe { _ = PostMessageW(Some(keyboard), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    pump(700);
    let ended = child.as_mut().unwrap().try_wait().ok().flatten();
    check("exits cleanly", ended.is_some_and(|s| s.success()), format!("{ended:?}"));
    check("desktop is fully restored", work() == before, show(work()));
    Ok(())
}

/// What came with 0.4: shortcuts of the trackpad, command keys, what is behind Glass, and a
/// setup for each app. The test window has focus, and the trackpad is shown.
fn newest(r: &mut Rig, data: &str, out: &str, button: HWND) {
    let saved = || std::fs::read_to_string(format!("{data}\\Bramble\\settings.txt")).unwrap_or_default();
    let has = |line: &str| saved().lines().any(|l| l == line);
    let tool = |name: &str| TOOLS.iter().position(|t| t.0 == name).unwrap() as u8;
    let keys = || KEYS.take().iter().map(|k| k.0).collect::<Vec<u32>>();
    let (main, edit) = (r.window, r.edit);

    // --- shortcuts of the trackpad
    let surface = r.layout.pad.unwrap().surface;
    let pad = r.on_screen(surface);
    let b = frame(button);
    unsafe { _ = SetCursorPos(b.right + 60, (b.top + b.bottom) / 2) };
    pump(60);
    let menus = MENUS.load(Relaxed);
    r.touch.down(0, pad);
    for _ in 0..24 {
        r.touch.to(0, pad);
        pump(30);
    }
    let early = MENUS.load(Relaxed) - menus;
    r.touch.up(0);
    pump(200);
    check("holding still, then lifting right-clicks", (early, MENUS.load(Relaxed) - menus) == (0, 1), format!("{early}, then {}", MENUS.load(Relaxed) - menus));
    let middle = MIDDLE.load(Relaxed);
    for (id, by) in [(0, -90), (1, 0), (2, 90)] {
        r.touch.down(id, (pad.0 + by, pad.1));
        pump(35);
    }
    for id in 0..3 {
        r.touch.up(id);
    }
    pump(250);
    check("three fingers that do not land at once middle-click", MIDDLE.load(Relaxed) - middle == 1, MIDDLE.load(Relaxed) - middle);
    let page = |r: &Rig, picking| GesturePage::new(picking, r.layout.width, r.layout.height, r.layout.scale);
    let open = |r: &mut Rig| {
        r.press(Control::Settings);
        r.choose(Tab::Themes, PanelTarget::Tab(Tab::Trackpad));
        r.choose(Tab::Trackpad, PanelTarget::Button(Button::Gestures));
    };
    let tap = |r: &mut Rig, at: Rect| {
        let at = r.on_screen(at);
        r.touch.tap(at);
        pump(450);
    };
    open(r);
    let row = page(r, None).rows.iter().find(|(g, _)| *g == Gesture::LeftCorner).unwrap().1;
    tap(r, row);
    r.picture(out, "live-gestures-choices");
    let choice = page(r, Some(Gesture::LeftCorner)).choices.iter().find(|(d, _)| *d == Does::Tool(tool("save"))).unwrap().1;
    tap(r, choice);
    r.picture(out, "live-gestures");
    let done = page(r, None).done;
    tap(r, done);
    r.choose(Tab::Trackpad, PanelTarget::Close);
    check("a corner can be given something to do", saved().contains("corner=save"), saved().lines().find(|l| l.starts_with("gesture_")).unwrap_or("not saved"));
    unsafe { _ = SetFocus(Some(edit)) };
    pump(200);
    keys();
    let corner = r.on_screen(Rect::new(surface.x + 6.0, surface.y + 6.0, 24.0, 24.0));
    r.touch.tap(corner);
    pump(300);
    let got = keys();
    check("tapping the corner does it", got == [0x11, 0x53], format!("{got:x?}"));
    open(r);
    let reset = page(r, None).reset;
    tap(r, reset);
    tap(r, done);
    r.choose(Tab::Trackpad, PanelTarget::Close);
    check("shortcuts can be reset", !saved().contains("gesture_"), "");

    // --- command keys
    unsafe { _ = SetFocus(Some(edit)) };
    r.clear();
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Keys));
    r.choose(Tab::Keys, PanelTarget::Button(Button::Commands));
    r.suit(Group::Other, None, true);
    let file = || std::fs::read_to_string(format!("{data}\\Bramble\\commands.txt")).unwrap_or_default();
    let command = |r: &mut Rig, list: &[Saved], draft: Option<Draft>, what: CommandTarget| {
        let mut p = CommandPage::new(list, r.side, r.layout.scale);
        p.draft = draft;
        p.fit(list, r.side, r.layout.scale);
        let at = match what {
            CommandTarget::Run(i) => Rect { w: p.cards[i].w / 2.0, ..p.cards[i] },
            CommandTarget::Edit(i) => CommandPage::edit(p.cards[i], p.scale),
            _ => p.header.iter().find(|(t, _)| *t == what).unwrap().1,
        };
        let at = r.on_screen(at);
        r.touch.tap(at);
        pump(400);
    };
    r.picture(out, "live-commands-empty");
    command(r, &[], None, CommandTarget::New);
    r.word("Greet");
    r.tap("\u{E751}");
    r.word("hi theree");
    r.tap("\u{E750}");
    r.picture(out, "live-commands-new");
    let leaked = r.text();
    command(r, &[], Some(Draft::new("")), CommandTarget::Save);
    let list = [Saved { name: "Greet".into(), text: "hi there\n".into() }];
    check("a command is written with Bramble's own keys", leaked.is_empty() && file().contains("Greet = hi there<Enter>"), format!("{leaked:?} {:?}", file().lines().last()));
    command(r, &list, None, CommandTarget::Run(0));
    pump(400);
    r.picture(out, "live-commands");
    r.expect("one tap types it and presses Enter", "hi there\r\n");
    r.word("ok");
    r.expect("and typing goes on beside the commands", "ok");
    command(r, &list, None, CommandTarget::Edit(0));
    for _ in 0..2 {
        command(r, &list, Some(Draft::of(0, &list[0])), CommandTarget::Delete);
    }
    check("it can be deleted", !file().contains("Greet"), "");
    command(r, &[], None, CommandTarget::Close);
    r.sync(Mode::Full, true);

    // --- what is behind Glass
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::UseTheme(ThemeId::Glass as usize));
    let mut looks = Vec::new();
    for (i, name) in [(2, "tinted"), (1, "blurred"), (0, "none")] {
        r.choose(Tab::Themes, PanelTarget::Choose(Item::Behind, i));
        r.choose(Tab::Themes, PanelTarget::Close);
        r.picture(out, &format!("live-glass-{name}"));
        looks.push((has(&format!("glass_background={name}")), std::fs::read(format!("{out}\\live-glass-{name}.bmp")).unwrap_or_default()));
        if i > 0 {
            r.press(Control::Settings);
        }
    }
    let differ = looks[0].1 != looks[1].1 && looks[1].1 != looks[2].1;
    check("the background of Glass can be chosen", looks.iter().all(|l| l.0) && differ, "");
    unsafe { _ = SetFocus(Some(edit)) };
    r.clear();
    let (g, h) = (r.key("g"), r.key("h"));
    r.touch.tap(((g.0 + h.0) / 2, g.1));
    pump(100);
    let got = r.text();
    check("with nothing behind the keys, the gaps still take touches", got == "g" || got == "h", format!("{got:?}"));
    r.clear();
    r.press(Control::Settings);
    r.choose(Tab::Themes, PanelTarget::UseTheme(0));

    // --- a setup for each app
    r.choose(Tab::Themes, PanelTarget::Tab(Tab::Apps));
    r.picture(out, "live-apps");
    r.choose(Tab::Apps, PanelTarget::Button(Button::Bar));
    let bars = |r: &Rig, group: Group, what: BarTarget| {
        let p = BarPage::new(group, &group.bar(), r.layout.width, r.layout.height, r.layout.scale);
        match what {
            BarTarget::Done => p.done,
            BarTarget::Reset => p.reset,
            BarTarget::Tool(t) => p.tiles().find(|x| x.0 == t).unwrap().1,
            BarTarget::Group(g) => p.groups.iter().find(|x| x.0 == g).unwrap().1,
        }
    };
    let at = bars(r, Group::Terminal, BarTarget::Group(Group::Browser));
    tap(r, at);
    let at = bars(r, Group::Browser, BarTarget::Tool(tool("find")));
    tap(r, at);
    r.picture(out, "live-bar-browser");
    let line = saved().lines().find(|l| l.starts_with("bar_left")).unwrap_or("not saved").to_string();
    check("browsers have an action bar of their own", line.starts_with("bar_left_browser=") && !line.contains("find"), &line);
    let at = bars(r, Group::Browser, BarTarget::Reset);
    tap(r, at);
    tap(r, done);
    unsafe { _ = SetFocus(Some(edit)) };
    r.press(Control::Trackpad);
    r.sync(Mode::Full, false);
    let height = |r: &Rig| r.at.bottom - r.at.top;
    let usual = height(r);
    for (name, group) in [("putty", Group::Terminal), ("chrome", Group::Browser)] {
        let Some(mut other) = Other::open(&mut r.touch, out, name) else {
            check(&format!("a window that passes for {name}"), false, "did not come to the front");
            continue;
        };
        (r.window, r.edit) = (other.window, other.edit);
        pump(1500);
        r.suit(group, None, false);
        r.picture(out, &format!("live-{name}"));
        match group {
            Group::Terminal => {
                check("a terminal brings the F1 to F12 row", height(r) > usual + 40, format!("{usual} -> {}", height(r)));
                r.word("ls /etc");
                r.expect("and its keys are where they show", "ls /etc");
            }
            _ => {
                let p = r.on_screen(r.layout.pad.unwrap().surface);
                let (mut a, mut b) = (POINT::default(), POINT::default());
                r.touch.down(0, p);
                r.touch.slide(0, p, (p.0 + 30, p.1), 6);
                unsafe { _ = GetCursorPos(&mut a) };
                r.touch.slide(0, (p.0 + 30, p.1), (p.0 + 80, p.1), 6);
                unsafe { _ = GetCursorPos(&mut b) };
                r.touch.up(0);
                pump(100);
                check("a browser brings the trackpad", b.x > a.x + 15, format!("{} -> {}", a.x, b.x));
                r.press(Control::Trackpad);
                r.suit(group, Some(false), false);
                r.word("wide");
                r.expect("its button puts it away for now", "wide");
                check("without changing the setup", has("trackpad=off") && !has("browser_trackpad=off"), "");
            }
        }
        other.close();
        (r.window, r.edit) = (main, edit);
        let e = frame(main);
        r.touch.tap((e.right - 60, e.bottom - 60));
        pump(200);
        unsafe { _ = SetFocus(Some(edit)) };
        pump(1500);
        r.sync(Mode::Full, false);
        r.clear();
        r.word("back");
        r.expect(&format!("after {name} everything is as usual again"), "back");
        check("and as high as before", height(r) == usual, format!("{usual} -> {}", height(r)));
    }
    r.press(Control::Trackpad);
    r.sync(Mode::Full, true);
}

/// A window of a program with another name: this one, copied.
struct Other {
    child: Child,
    window: HWND,
    edit: HWND,
}

impl Other {
    fn open(touch: &mut Touch, out: &str, name: &str) -> Option<Self> {
        let exe = format!("{out}\\{name}.exe");
        std::fs::copy(std::env::current_exe().ok()?, &exe).ok()?;
        let child = Command::new(&exe).arg("window").spawn().ok()?;
        unsafe { _ = AllowSetForegroundWindow(child.id()) };
        let mut other = Self { child, window: HWND::default(), edit: HWND::default() };
        let t = Instant::now();
        while t.elapsed().as_millis() < 4000 {
            pump(400);
            unsafe {
                let Ok(w) = FindWindowW(w!("BrambleOther"), None) else { continue };
                if GetForegroundWindow() != w {
                    let r = frame(w);
                    touch.tap((r.right - 30, r.bottom - 30));
                    pump(200);
                }
                if GetForegroundWindow() == w {
                    other.window = w;
                    other.edit = FindWindowExW(Some(w), None, w!("EDIT"), None).ok()?;
                    return Some(other);
                }
            }
        }
        other.close();
        None
    }
    fn close(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
    /// What the copy does: a text box, for a minute at most.
    fn be() -> Result<()> {
        unsafe {
            _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            extern "system" fn plain(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
                unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
            }
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("BrambleOther"), hbrBackground: HBRUSH(6 as _), ..Default::default() });
            let win = CreateWindowExW(WS_EX_TOPMOST, w!("BrambleOther"), w!("Another program"), WS_POPUP | WS_CAPTION | WS_VISIBLE,
                100, 100, 700, 300, None, None, None, None)?;
            let edit = CreateWindowExW(Default::default(), w!("EDIT"), PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32), 20, 20, 600, 180, Some(win), None, None, None)?;
            _ = SetForegroundWindow(win);
            _ = SetFocus(Some(edit));
        }
        pump(60_000);
        Ok(())
    }
}

fn clips_of(text: &str) -> (Clips, u64) {
    let mut clips = Clips::default();
    clips.add(Body::Text(text.into()), 50);
    let id = clips.list[0].id;
    (clips, id)
}

fn somebody_plays() -> bool {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    Manager::RequestAsync().and_then(|m| m.join()).and_then(|m| m.GetCurrentSession()).is_ok()
}

/// Looks like a music player to Windows, but makes no sound.
struct Player(SystemMediaTransportControls);

impl Player {
    fn new(window: HWND) -> Result<Self> {
        let controls: SystemMediaTransportControls =
            unsafe { windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(window)? };
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.ButtonPressed(&TypedEventHandler::new(|_, e: windows::core::Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
            let value = match e.ok()?.Button()? {
                SystemMediaTransportControlsButton::Pause => 1,
                SystemMediaTransportControlsButton::Play => 100,
                SystemMediaTransportControlsButton::Next => 10_000,
                _ => 0,
            };
            PLAYER.fetch_add(value, Relaxed);
            Ok(())
        }))?;
        Ok(Self(controls))
    }
    fn play(&self, title: &str, artist: &str) -> Result<()> {
        let shown = self.0.DisplayUpdater()?;
        shown.SetType(MediaPlaybackType::Music)?;
        shown.MusicProperties()?.SetTitle(&title.into())?;
        shown.MusicProperties()?.SetArtist(&artist.into())?;
        shown.Update()?;
        self.set(MediaPlaybackStatus::Playing)
    }
    fn set(&self, status: MediaPlaybackStatus) -> Result<()> {
        self.0.SetPlaybackStatus(status)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        _ = self.0.SetIsEnabled(false);
    }
}

/// Copies things, then uses the built-in clipboard.
fn clipboard_page(r: &mut Rig, data: &str, out: &str) {
    let lines: String = (0..4000).map(|i| format!("{i:04} The quick brown fox jumps over the lazy dog.\n")).collect();
    let long = lines.replace('\n', "\r\n");
    // Bramble knows the text from the copy test already. Numbers have to match its own.
    let mut clips = Clips::default();
    clips.add(Body::Text("two".into()), 50);
    for text in ["ssh me@example.com -p 22 | tee ~/Log_1.txt", &long] {
        Clipboard(Some(text.encode_utf16().collect())).restore();
        clips.add(Body::Text(text.into()), 50);
        pump(350);
    }
    picture_to_clipboard(320, 200);
    pump(700);
    let seen = ClipPage::new(&clips, r.side, r.layout.scale).cards.len();
    // Pictures have a number too; an empty stand-in keeps the order.
    clips.add(Body::Text("picture".into()), 50);
    let id = |clips: &Clips, start: &str| clips.list.iter().find(|c| c.preview.starts_with(start)).unwrap().id;
    let (command, large, picture) = (id(&clips, "ssh"), id(&clips, "0000"), id(&clips, "picture"));
    println!("clips before the picture: {seen}");

    r.press(Control::Clipboard);
    r.picture(out, "live-clipboard");
    r.clip(&clips, None, ClipTarget::Paste(command));
    pump(200);
    r.expect("a clip is pasted with one tap", "ssh me@example.com -p 22 | tee ~/Log_1.txt");
    r.word("ok");
    r.expect("and typing goes on", "ok");
    let (x, y) = r.on_screen(r.layout.pad.unwrap().surface);
    let (mut a, mut b) = (POINT::default(), POINT::default());
    r.touch.down(0, (x, y));
    r.touch.slide(0, (x, y), (x + 30, y), 6);
    unsafe { _ = GetCursorPos(&mut a) };
    r.touch.slide(0, (x + 30, y), (x + 80, y), 6);
    unsafe { _ = GetCursorPos(&mut b) };
    r.touch.up(0);
    pump(100);
    check("after that the trackpad is back", b.x > a.x + 15, format!("{} -> {}", a.x, b.x));

    unsafe { SendMessageW(r.edit, 0x00C5, Some(WPARAM(4_000_000)), Some(LPARAM(0))) }; // no length limit
    r.press(Control::Clipboard);
    let t = Instant::now();
    r.clip(&clips, None, ClipTarget::Paste(large));
    pump(500);
    let n = unsafe { SendMessageW(r.edit, WM_GETTEXTLENGTH, None, None) }.0 as usize;
    check("a very long text is pasted whole", n == long.len(), format!("{n} of {} characters, {} ms", long.len(), t.elapsed().as_millis()));
    r.clear();

    r.press(Control::Clipboard);
    r.clip(&clips, None, ClipTarget::Open(command));
    r.picture(out, "live-clip-open");
    r.clip(&clips, Some(command), ClipTarget::Pin(command));
    let files = || std::fs::read_dir(format!("{data}\\Bramble\\clips")).map(|d| d.count()).unwrap_or(0);
    let kept = files();
    r.clip(&clips, Some(command), ClipTarget::Pin(command));
    check("pinning keeps a clip on disk, unpinning removes it", (kept, files()) == (1, 0), format!("{kept} then {}", files()));
    KEYS.take();
    r.clip(&clips, Some(command), ClipTarget::TypeOut(command));
    pump(1600);
    let keys = KEYS.take().len();
    let got = r.text();
    check("a clip is typed out key by key", got == "ssh me@example.com -p 22 | tee ~/Log_1.txt" && keys >= 42, format!("{keys} keys, {got:?}"));
    r.clear();
    r.clip(&clips, Some(command), ClipTarget::Back);
    r.clip(&clips, None, ClipTarget::Open(picture));
    r.picture(out, "live-clip-picture");
    KEYS.take();
    r.clip(&clips, None, ClipTarget::Close);
    r.press(Control::Clipboard);
    r.clip(&clips, None, ClipTarget::Paste(picture));
    pump(250);
    let keys: Vec<u32> = KEYS.take().iter().map(|k| k.0).collect();
    use windows::Win32::System::DataExchange::*;
    let there = unsafe { IsClipboardFormatAvailable(8).is_ok() && IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("PNG"))).is_ok() };
    check("a picture is put on the clipboard and pasted", there && keys == [0x11, 0x56], format!("{keys:x?}"));
    r.clear();
}

/// Copies a picture the way a screenshot tool does.
fn picture_to_clipboard(w: i32, h: i32) {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let head = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut bytes = unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), 40) }.to_vec();
    for y in 0..h {
        for x in 0..w {
            bytes.extend([(x * 255 / w) as u8, (y * 255 / h) as u8, 160, 255]);
        }
    }
    unsafe {
        if OpenClipboard(None).is_ok() {
            _ = EmptyClipboard();
            if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(m) as *mut u8, bytes.len());
                _ = GlobalUnlock(m);
                _ = SetClipboardData(8, Some(HANDLE(m.0)));
            }
            _ = CloseClipboard();
        }
    }
}

/// The user's clipboard text, put back after the copy test.
struct Clipboard(Option<Vec<u16>>);
impl Clipboard {
    fn save() -> Option<Self> {
        use windows::Win32::System::DataExchange::*;
        use windows::Win32::System::Memory::*;
        unsafe {
            if CountClipboardFormats() == 0 {
                return Some(Self(None));
            }
            // Pictures and files cannot be put back faithfully, so leave those alone.
            if IsClipboardFormatAvailable(13).is_err() || IsClipboardFormatAvailable(15).is_ok() || IsClipboardFormatAvailable(2).is_ok() {
                return None;
            }
            OpenClipboard(None).ok()?;
            let text = GetClipboardData(13).ok().map(|h| {
                let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
                let n = (0..).take_while(|&i| *p.add(i) != 0).count();
                let v = std::slice::from_raw_parts(p, n).to_vec();
                _ = GlobalUnlock(HGLOBAL(h.0));
                v
            });
            _ = CloseClipboard();
            Some(Self(text))
        }
    }
    fn restore(self) {}
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        use windows::Win32::System::DataExchange::*;
        use windows::Win32::System::Memory::*;
        unsafe {
            if OpenClipboard(None).is_ok() {
                _ = EmptyClipboard();
                if let Some(mut t) = self.0.take() {
                    t.push(0);
                    if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) {
                        std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(h) as *mut u16, t.len());
                        _ = GlobalUnlock(h);
                        _ = SetClipboardData(13, Some(HANDLE(h.0)));
                    }
                }
                _ = CloseClipboard();
            }
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("window") {
        _ = Other::be();
        return;
    }
    let mut args = std::env::args().skip(1);
    let (exe, out) = (args.next().expect("path to bramble.exe"), args.next().unwrap_or(".".into()));
    let mut child = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&exe, &out, &mut child)));
    // Whatever happened, do not leave the desktop squeezed.
    if let Some(mut c) = child
        && !matches!(c.try_wait(), Ok(Some(_)))
    {
        if let Ok(k) = unsafe { FindWindowW(w!("BrambleKeyboard"), None) } {
            unsafe { _ = PostMessageW(Some(k), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            std::thread::sleep(Duration::from_millis(800));
        }
        if !matches!(c.try_wait(), Ok(Some(_))) {
            _ = c.kill();
        }
    }
    let failed = FAILED.load(Relaxed);
    match &result {
        Ok(Ok(())) if failed == 0 => println!("ALL PASSED"),
        Ok(Ok(())) => println!("{failed} FAILED"),
        Ok(Err(e)) => println!("STOPPED: {e}"),
        Err(_) => println!("STOPPED (see message above), {failed} failed before that"),
    }
    std::process::exit(if matches!(result, Ok(Ok(()))) && failed == 0 { 0 } else { 1 });
}
