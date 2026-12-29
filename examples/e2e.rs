//! Drives a running Bramble with injected touches and checks what arrives in a test window.
//! Usage: cargo run --example e2e -- <bramble.exe> <folder for pictures>
//! It types only while its own window has focus, and stops otherwise.

use bramble::layout::{Action, Control, Layout, Mode, Rect, Zone, vk};
use bramble::panel::{Panel, PanelTarget};
use bramble::settings::{Item, Settings, Tab};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

static CLICKS: AtomicI32 = AtomicI32::new(0);
static MENUS: AtomicI32 = AtomicI32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);
static FAILED: AtomicI32 = AtomicI32::new(0);

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if wp.0 == 7 => _ = CLICKS.fetch_add(1, Relaxed),
        WM_CONTEXTMENU => _ = MENUS.fetch_add(1, Relaxed),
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
    layout: Layout,
    at: RECT,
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
        let s = Settings { mode, ..Settings::default() }.with(Item::Trackpad, pad as usize);
        self.layout = Layout::new(&s, self.nav, w, h, scale);
    }
    fn panel(&self, tab: Tab) -> Panel {
        Panel::new(tab, self.layout.width, self.layout.height, self.layout.scale)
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
        };
        let at = self.on_screen(r);
        self.touch.tap(at);
        pump(450);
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
        let r = frame(self.keyboard);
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

    let mut r = Rig { keyboard, window: win, edit, touch: Touch::default(), nav: false,
        layout: Layout::new(&Settings::default(), false, 800.0, 400.0, 1.0), at: before };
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
    r.touch.down(0, a);
    for _ in 0..25 {
        r.touch.to(0, a); // injected contacts expire unless they keep reporting
        pump(30);
    }
    r.touch.up(0);
    pump(60);
    let n = r.text().len();
    r.clear();
    check("holding a key repeats", (5..=16).contains(&n), n);

    // --- select, copy, paste
    r.word("one two");
    r.tap("Select");
    for _ in 0..3 {
        r.tap("\u{E76B}");
    }
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(edit, 0x00B0, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    check("Select + arrows highlights", (from, to) == (4, 7), format!("{from}..{to}"));
    let clip = Clipboard::save();
    if let Some(clip) = clip {
        r.tap("Copy");
        r.tap("Fn");
        r.tap("\u{E76C}"); // End
        r.tap("Paste");
        r.tap("Paste");
        r.expect("Copy then Paste", "one twotwotwo");
        clip.restore();
    } else {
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
    check("trackpad tap clicks", CLICKS.load(Relaxed) == 1, CLICKS.load(Relaxed));
    let left_button = r.on_screen(r.layout.pad.unwrap().left);
    r.touch.tap(left_button);
    pump(100);
    check("left button clicks", CLICKS.load(Relaxed) == 2, CLICKS.load(Relaxed));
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
    for (i, name) in ["modern", "light", "glass", "clear", "blackberry"].into_iter().enumerate() {
        r.choose(Tab::Look, PanelTarget::Choose(Item::Theme, i));
        r.choose(Tab::Look, PanelTarget::Close);
        r.picture(out, &format!("live-{name}"));
        r.press(Control::Settings);
    }
    r.choose(Tab::Look, PanelTarget::Choose(Item::Theme, 0));
    r.choose(Tab::Look, PanelTarget::Tab(Tab::Keys));
    let was = r.at;
    r.choose(Tab::Keys, PanelTarget::Choose(Item::Height, 2));
    r.sync(Mode::Full, true);
    check("a larger keyboard takes more room", r.at.top < was.top && work().bottom == r.at.top, format!("{} -> {}", show(was), show(r.at)));
    r.choose(Tab::Keys, PanelTarget::Choose(Item::Height, 1));
    r.sync(Mode::Full, true);
    r.choose(Tab::Keys, PanelTarget::Close);
    let saved = std::fs::read_to_string(format!("{data}\\Bramble\\settings.txt")).unwrap_or_default();
    check("settings are saved", saved.contains("theme=modern") && saved.contains("height=medium"), saved.lines().count());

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
    fn restore(self) {
        use windows::Win32::System::DataExchange::*;
        use windows::Win32::System::Memory::*;
        unsafe {
            if OpenClipboard(None).is_ok() {
                _ = EmptyClipboard();
                if let Some(mut t) = self.0 {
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
