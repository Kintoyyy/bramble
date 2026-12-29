//! Keyboard state: what each finger is doing and what that sends.
//! Window changes are returned as `Command`s so they run without `App` borrowed.

use crate::clipboard::Clipboard;
use crate::helper::{Helper, Kind};
use crate::input::{self, Batch, PRESS, RELEASE, caps_lock_on};
use crate::media::{Song, Watcher};
use crate::typing::{Edit, Typing};
use bramble::apps::Group;
use bramble::clips::{Clips, Pixels};
use bramble::commands::Saved;
use bramble::gestures::{Does, Gesture};
use bramble::hold::{Popup, others};
use bramble::layout::{Action, Control, Key, Layout, Mode, Rect, TOOLS, Target, WheelPart, Zone, is_navigation, repeats, vk};
use bramble::mods::{Mod, Mods};
use bramble::motion::Fx;
use bramble::pointer::{Area, Fence};
use bramble::render::{LARGE, Live, Look, Painter, Strip};
use bramble::settings::{Item, Settings, Tab};
use bramble::slide::Slide;
use bramble::theme::{OwnTheme, Style};
use bramble::trackpad::{Button, Out, Trackpad};
use bramble::wallpaper::{Blurred, SHRINK};
use bramble::words::Tap;
use page::{Page, Touch, TypeOut};
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::Result;

mod page;

/// How far to push the pointer against the keyboard to get it to the other side.
const ACROSS: f32 = 90.0;
/// An arrow of the scroll strip that is held this long keeps going.
const GLIDE_AFTER_MS: u32 = 320;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Hide,
    SetMode(Mode),
    /// The settings or the page changed in a way that moves things around.
    Arrange,
    /// The clipboard and the trackpad change places; the keys stay calm.
    Swap,
    /// The settings changed how things look or what Windows should do.
    Refresh,
    /// Put the window's top-left corner here (screen pixels).
    MoveTo(i32, i32),
    /// New size of the mini keyboard in pixels.
    Resize(i32, i32),
    StartRepeat(u32),
    /// Text from the clipboard is waiting to be typed out.
    TypeOut,
    /// Show the folder with the user's own themes.
    ThemeFolder,
    Website,
    /// Windows' own settings for touch.
    TouchSettings,
}

enum Held {
    /// `shift` is held just for this key because select mode is on.
    Key { index: usize, code: u16, shift: bool },
    /// Space types on release, because it might turn into a slide.
    Space { index: usize, slide: Slide, typed: bool },
    /// Did its job on touch-down; `again` is repeated while it is held.
    Done { index: usize, again: Option<&'static [u16]> },
    Mod { index: usize, which: Mod },
    Control { index: usize, which: Control },
    Suggestion(usize),
    Page(Touch),
    Grip { dx: i32, dy: i32 },
    /// Distance from the finger to the corner being dragged.
    Resize { dx: f32, dy: f32 },
    Pad,
    PadButton(Button),
    /// Wrote something into a new command key instead of an app.
    Draft { index: usize, action: Action },
    /// Held so long that its other characters came up. It has typed its own already.
    Others { index: usize, popup: Popup },
    /// The thumb on the scroll strip, and which part of it is held.
    Wheel { part: WheelPart, y: f32 },
}

pub struct App {
    pub settings: Settings,
    /// The user's own themes.
    own: Vec<OwnTheme>,
    pub visible: bool,
    /// Something was dragged and is not saved yet.
    pub unsaved: bool,
    pub fx: Fx,
    pub typing: Typing,
    /// Name of the button that was just pressed.
    pub caption: Option<&'static str>,
    /// It is new, and has to go again some time.
    pub caption_new: bool,
    /// Watches for things that play, if the settings want that.
    pub watcher: Option<Watcher>,
    /// What it said last, and the name of what is playing.
    heard: Option<Song>,
    song: String,
    pub painter: Painter,
    layout: Layout,
    nav: bool,
    page: Option<Page>,
    /// Shown in place of a button's title once it has done its job.
    status: Option<&'static str>,
    mods: Mods,
    pad: Trackpad,
    /// Where the trackpad has put the pointer.
    pointer: (i32, i32),
    fence: Fence,
    /// The trackpad was used, so the pointer has to go again some time.
    pub pad_used: bool,
    /// The trackpad has made way because a text box is selected.
    pad_away: bool,
    /// It opened because of a tap on a text box, so it may close by itself too.
    pub opened_itself: bool,
    /// It was asked back for this text box.
    pad_back: bool,
    /// It was switched on or off for the program that is in use, whose setup says otherwise.
    pad_asked: Option<bool>,
    /// What kind of program is in use, and the one that the keyboard is set up for.
    group: Group,
    suited: Group,
    pub clipboard: Option<Clipboard>,
    pub clips: Clips,
    /// The picture that is open on the clipboard page.
    large: Option<(u64, Pixels)>,
    type_out: Option<TypeOut>,
    /// What the command keys type.
    saved: Vec<Saved>,
    /// Top-left corner of the window on screen.
    pub origin: (i32, i32),
    /// Short side of the screen in pixels.
    pub short: f32,
    select: bool,
    caps: bool,
    fingers: Vec<(u32, Held)>,
    repeating: Option<u32>,
    /// Modifiers were engaged for the current two-finger scroll.
    scroll_mods: bool,
    target: Option<ID2D1HwndRenderTarget>,
    base: Option<(Look, ID2D1Bitmap)>,
    /// Blurred wallpaper for the Glass theme, and the same as a picture on the GPU.
    pub wallpaper: Option<Blurred>,
    frost: Option<ID2D1Bitmap>,
    started: std::time::Instant,
}

impl App {
    pub fn new(settings: Settings, helper: Helper) -> Result<Self> {
        let own = Settings::themes_folder().map(|f| OwnTheme::load_all(&f)).unwrap_or_default();
        let mut painter = Painter::new(settings.theme(&own))?;
        painter.use_settings(&settings, &own);
        Ok(Self {
            own,
            visible: false,
            unsaved: false,
            fx: Fx::new(settings.motion()),
            typing: Typing::new(helper),
            caption: None,
            caption_new: false,
            watcher: None,
            heard: None,
            song: String::new(),
            painter,
            layout: Layout::new(&settings, false, 1000.0, 400.0, 1000.0, 1.0),
            nav: false,
            page: None,
            status: None,
            mods: Mods::default(),
            pad: Trackpad::new(1.0, settings.feel()),
            pointer: (0, 0),
            fence: Fence::default(),
            pad_used: false,
            pad_away: false,
            opened_itself: false,
            pad_back: false,
            pad_asked: None,
            group: Group::Other,
            suited: Group::Other,
            clipboard: None,
            clips: Clips::default(),
            large: None,
            type_out: None,
            saved: Vec::new(),
            origin: (0, 0),
            short: 1000.0,
            select: false,
            caps: caps_lock_on(),
            fingers: Vec::new(),
            repeating: None,
            scroll_mods: false,
            target: None,
            base: None,
            wallpaper: None,
            frost: None,
            started: std::time::Instant::now(),
            settings,
        })
    }

    /// Milliseconds, for animations.
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    pub fn resize(&mut self, w: i32, h: i32, scale: f32) {
        self.release_all();
        self.typing.forget();
        self.fx.clear();
        self.pad = Trackpad::new(scale, self.settings.feel());
        self.fit(w, h, scale);
    }

    /// Lays everything out again for a new size, keeping what the fingers are doing.
    pub fn fit(&mut self, w: i32, h: i32, scale: f32) {
        self.layout = Layout::new(&self.shown(), self.nav, w as f32, h as f32, self.short, scale);
        self.pad.area = self.layout.pad.map(|p| p.surface).unwrap_or_default();
        self.fit_page();
        self.base = None;
        if let Some(t) = &self.target {
            let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
            if unsafe { t.Resize(&size) }.is_err() {
                self.target = None;
            }
        }
    }

    /// Takes over settings that do not move anything.
    pub fn refresh(&mut self) {
        self.painter.use_settings(&self.settings, &self.own);
        self.pad.feel = self.settings.feel();
        self.fx.level = self.settings.motion();
        self.base = None;
        self.frost = None;
        if let Some(c) = &self.clipboard {
            c.watch(self.settings.on(Item::Clips), self.settings.on(Item::ClipImages));
        }
        self.clips.trim(self.settings.get(Item::ClipCount));
    }

    /// The settings with what is only so for the moment.
    pub fn shown(&self) -> Settings {
        let on = self.wants_pad() && !self.pad_away;
        Settings { clips: self.beside_open(), ..self.settings.suited(self.suited) }.with(Item::Trackpad, on as i32)
    }

    /// Whether a page is open that takes the place of the keys.
    pub fn page_open(&self) -> bool {
        self.page.is_some() && !self.beside_open()
    }

    pub fn page_shown(&self) -> bool {
        self.page.is_some()
    }

    pub fn close_page(&mut self) {
        self.page = None;
        self.large = None;
        self.type_out = None;
    }

    /// Whether there is a trackpad in this program.
    fn wants_pad(&self) -> bool {
        self.pad_asked.or(self.settings.pad_for(self.suited)).unwrap_or(self.settings.on(Item::Trackpad))
    }

    /// Whether the trackpad should make way for the text box that has focus.
    fn wants_pad_away(&self) -> bool {
        let text = self.typing.kind != Kind::Nothing;
        text && !self.pad_back && self.settings.on(Item::PadAway) && self.wants_pad()
    }

    /// Another program is in use now.
    pub fn enter_program(&mut self, group: Group) {
        self.group = group;
    }

    /// Whether the two kinds of programs look any different.
    fn differs(&self, a: Group, b: Group) -> bool {
        a != b && self.settings.suited(a) != self.settings.suited(b)
    }

    /// Something else has focus. Returns true if the keyboard has to change for it.
    pub fn focus_moved(&mut self) -> bool {
        self.pad_back &= self.typing.kind != Kind::Nothing;
        self.wants_pad_away() != self.pad_away || self.differs(self.group, self.suited)
    }

    /// Sets the keyboard up for the program and the text box that have focus. The window has to
    /// be arranged after this.
    pub fn settle_focus(&mut self) {
        if self.group != self.suited {
            let before = std::mem::replace(&mut self.suited, self.group);
            self.pad_asked = None;
            if self.visible && self.differs(before, self.suited) {
                self.say(self.suited.greeting());
            }
        }
        self.pad_away = self.wants_pad_away();
    }

    /// Takes in what the watcher has found out. The buttons wait until no finger is on the
    /// keyboard, because they push others aside. Returns true if there is something new to see.
    pub fn settle_media(&mut self) -> bool {
        match &self.watcher {
            Some(w) => self.heard = w.news.try_iter().last().or(self.heard.take()),
            None => self.heard = Some(Song::default()),
        }
        if self.touched() {
            return false;
        }
        let Some(song) = self.heard.take() else { return false };
        let moves = song.playing != self.settings.media;
        if !moves && song.title == self.song {
            return false;
        }
        self.settings.media = song.playing;
        self.song = song.title;
        if moves {
            self.fx.clear();
            self.fit(self.layout.width as i32, self.layout.height as i32, self.layout.scale);
        }
        true
    }

    pub fn touched(&self) -> bool {
        !self.fingers.is_empty()
    }

    fn touches(&self) -> impl Iterator<Item = Touch> + '_ {
        self.fingers.iter().filter_map(|(_, h)| if let Held::Page(t) = h { Some(*t) } else { None })
    }

    /// Whether every frame has something new to show.
    pub fn moving(&self) -> bool {
        self.visible && (self.fx.busy() || self.page_busy())
    }

    /// Whether a flick on the trackpad is still scrolling.
    pub fn rolling(&self) -> bool {
        self.pad.rolling()
    }

    pub fn roll(&mut self) {
        let now = self.now();
        if let Some(out) = self.pad.roll(now) {
            Batch::default().mouse(out).send();
        }
    }

    /// Lets the keys fly in from the bottom middle.
    pub fn enter(&mut self) {
        if !self.page_open() {
            let now = self.now();
            self.fx.enter(self.layout.width / 2.0, self.layout.height, now);
        }
    }

    // ---- sending ---------------------------------------------------------

    fn press(&mut self, code: u16) -> bool {
        self.mods.begin_key();
        let mut b = Batch::default();
        b.mods(self.mods.sync(true));
        let shift = self.select && is_navigation(code) && !self.mods.active(Mod::Shift);
        if shift {
            b.key(vk::SHIFT, PRESS);
        }
        b.key(code, PRESS).send();
        shift
    }

    fn release(&mut self, code: u16, shift: bool) {
        self.mods.end_key();
        let mut b = Batch::default();
        b.key(code, RELEASE);
        if shift {
            b.key(vk::SHIFT, RELEASE);
        }
        b.mods(self.mods.sync(false)).send();
        if code == vk::CAPITAL {
            self.caps = !self.caps;
        }
    }

    fn tap(&mut self, code: u16) {
        let shift = self.press(code);
        self.release(code, shift);
    }

    fn chord(&mut self, keys: &[u16]) {
        self.mods.begin_key(); // spends a waiting modifier so it cannot leak into the next key
        self.mods.end_key();
        Batch::default().mods(self.mods.sync(false)).chord(keys).send();
    }

    fn edit(&mut self, edit: Edit) {
        Batch::default().mods(self.mods.sync(false)).replace(edit.back, &edit.text).send();
    }

    fn mouse(&mut self, outs: Vec<Out>) {
        let mut b = Batch::default();
        for out in outs {
            match out {
                Out::Down(_) => {
                    self.typing.forget(); // the click may move the cursor
                    self.mods.begin_key();
                    b.mods(self.mods.sync(true)).mouse(out);
                }
                Out::Up(_) => {
                    self.mods.end_key();
                    b.mouse(out).mods(self.mods.sync(false));
                }
                Out::Scroll { .. } => {
                    if !std::mem::replace(&mut self.scroll_mods, true) {
                        self.mods.begin_key();
                        b.mods(self.mods.sync(true)); // Ctrl + scroll zooms
                    }
                    b.mouse(out);
                }
                Out::Move(dx, dy) => {
                    let (screen, keyboard) = self.areas();
                    let across = (ACROSS * self.layout.scale) as i32;
                    self.pointer = self.fence.step(self.pointer, (dx, dy), screen, keyboard, across);
                    b.pointer_to(self.pointer, input::desktop());
                }
                Out::Back | Out::Forward => {
                    self.typing.forget();
                    b.mouse(out);
                }
                Out::Gesture(_) => {}
            }
        }
        b.send();
    }

    /// Does what the settings say about the gesture among these, if there is one.
    fn gesture(&mut self, outs: &[Out]) -> Option<Command> {
        let gesture = outs.iter().find_map(|o| if let Out::Gesture(g) = o { Some(*g) } else { None })?;
        match self.settings.gestures.get(gesture) {
            Does::Nothing => None,
            Does::Click(b) => {
                self.mouse(vec![Out::Down(b), Out::Up(b)]);
                None
            }
            Does::Tool(tool) => self.use_tool(tool, gesture),
        }
    }

    /// The same as tapping this button on the action bar, which may not even be there.
    fn use_tool(&mut self, tool: u8, by: Gesture) -> Option<Command> {
        let key = &TOOLS[tool as usize].1;
        self.say(key.name);
        match key.action {
            Action::Control(c) => return self.control(c),
            Action::Select => {
                self.typing.forget();
                self.set_select(!self.select);
            }
            Action::Chord(keys) => {
                self.typing.forget();
                if self.select {
                    self.set_select(false);
                }
                // Left and right take turns the other way round.
                let back = by == Gesture::ThreeLeft && keys == [vk::MENU, vk::TAB];
                self.chord(if back { &[vk::MENU, vk::SHIFT, vk::TAB] } else { keys });
            }
            Action::Key(code) => {
                if !(vk::VOLUME_MUTE..=vk::MEDIA_PLAY).contains(&code) {
                    self.typing.forget();
                }
                self.tap(code);
            }
            Action::Mod(_) => {}
        }
        None
    }

    /// Shows the name of a button on the action bar for a moment.
    fn say(&mut self, name: &'static str) {
        self.caption = Some(name);
        self.caption_new = true;
    }

    /// All screens together, and this window.
    fn areas(&self) -> (Area, Area) {
        let all = input::desktop();
        let (x, y) = self.origin;
        (
            Area { left: all.left, top: all.top, right: all.right, bottom: all.bottom },
            Area { left: x, top: y, right: x + self.layout.width as i32, bottom: y + self.layout.height as i32 },
        )
    }

    /// Windows hides the pointer whenever a finger lands or lifts. Putting it where it already
    /// is brings it back at once.
    fn show_pointer(&mut self) {
        Batch::default().pointer_to(self.pointer, input::desktop()).send();
        self.pad_used = true;
    }

    /// Where the trackpad left the pointer, unless a mouse has taken it elsewhere since.
    pub fn left_pointer(&self) -> bool {
        let (x, y) = input::pointer();
        (x - self.pointer.0).abs() <= 2 && (y - self.pointer.1).abs() <= 2
    }

    fn set_select(&mut self, on: bool) {
        self.select = on;
        let outs = self.pad.set_selecting(on);
        self.mouse(outs);
    }

    /// Types spaces that were waiting to see whether they become a slide, so that
    /// fast typing keeps its order.
    fn flush_spaces(&mut self) {
        let mut waiting = 0;
        for (_, held) in &mut self.fingers {
            if let Held::Space { slide, typed, .. } = held
                && !slide.sliding
                && !std::mem::replace(typed, true)
            {
                waiting += 1;
            }
        }
        for _ in 0..waiting {
            self.type_space();
        }
    }

    fn type_space(&mut self) {
        if self.select {
            self.set_select(false);
        }
        if self.shortcut() {
            self.typing.forget();
        } else if let Some(e) = self.typing.finish(&mut self.settings, &self.layout) {
            self.edit(e);
        }
        self.tap(vk::SPACE);
    }

    /// Whether the next key is part of a shortcut rather than text.
    fn shortcut(&self) -> bool {
        [Mod::Ctrl, Mod::Alt, Mod::Win].into_iter().any(|m| self.mods.active(m))
    }

    /// The character a key will type right now, in lower case, and whether it is a capital.
    fn char_of(&self, key: &Key) -> Option<(char, bool)> {
        let one = |s: &str| s.chars().next().filter(|c| c.is_ascii() && s.len() == 1);
        let shift = self.mods.active(Mod::Shift);
        if self.mods.active(Mod::Fn) && key.fn_action.is_some() {
            return Some((one(key.fn_label)?, false));
        }
        match key.char()? {
            c if c.is_ascii_lowercase() => Some((c, shift != self.caps)),
            _ if shift => Some((one(key.shift)?, false)),
            c => Some((c, false)),
        }
    }

    /// Tells the word helper about a key before it is sent. Returns true if there is nothing
    /// left to send.
    fn follow(&mut self, key: &Key, code: u16, x: f32, y: f32) -> bool {
        match self.char_of(key) {
            _ if self.shortcut() => self.typing.forget(),
            _ if code == vk::BACK => {
                if let Some(e) = self.typing.deleted(&self.settings) {
                    self.edit(e);
                    return true;
                }
            }
            Some((ch, upper)) => {
                let near = self.layout.letters_near(x, y, &self.settings.aim);
                self.typing.typed(Tap { ch, upper, near, x, y }, &mut self.settings, &self.layout);
            }
            None => self.typing.forget(),
        }
        false
    }

    // ---- fingers ---------------------------------------------------------

    /// `x, y` are relative to the window; `sx, sy` is its position on screen.
    pub fn finger_down(&mut self, id: u32, x: f32, y: f32, time: u32, is_mouse: bool) -> Option<Command> {
        // Any touch stops the typing.
        if self.fx.leaving() || self.type_out.take().is_some() {
            return None;
        }
        if self.page_open() || (self.beside_open() && self.layout.side.is_some_and(|r| r.contains(x, y))) {
            let touch = self.page_down(x, y)?;
            let grip = touch.target.is_none() && self.layout.hit(x, y) == Some(Target::Grip);
            let nudges = matches!(touch.target, Some(page::PageTarget::Panel(bramble::panel::PanelTarget::Nudge(..))));
            self.fingers.push((id, if grip { Held::Grip { dx: x as i32, dy: y as i32 } } else { Held::Page(touch) }));
            self.repeating = nudges.then_some(id);
            return nudges.then_some(Command::StartRepeat(420));
        }
        if !self.typing.strip.is_empty() && self.layout.strip.contains(x, y) {
            let n = self.typing.strip.len();
            let i = (0..n).find(|i| self.layout.strip.slice(*i, n).contains(x, y))?;
            self.fingers.push((id, Held::Suggestion(i)));
            return None;
        }
        let bonus = |ch| self.typing.bonus(ch);
        let plain = self.shortcut() || self.mods.active(Mod::Fn) || !self.settings.on(Item::Learn);
        let target = if plain { self.layout.hit(x, y) } else { self.layout.aimed(x, y, &self.settings.aim, bonus) }?;
        let held = match target {
            Target::Key(index) => return self.key_down(id, index, x, y, time),
            Target::Grip => Held::Grip { dx: x as i32, dy: y as i32 },
            Target::Resize => Held::Resize { dx: self.layout.width - x, dy: self.layout.height - y },
            // The mouse pointer cannot drive the pad that is driving it.
            Target::Pad if is_mouse => return None,
            Target::Pad => {
                self.start_pointer();
                let outs = self.pad.down(id, x, y, time);
                self.mouse(outs);
                Held::Pad
            }
            Target::Wheel(_) if is_mouse => return None,
            Target::Wheel(part) => {
                self.start_pointer();
                let held = Held::Wheel { part, y };
                if part == WheelPart::Track {
                    self.pad.strip_down(y, time);
                } else {
                    let out = self.pad.notch(part == WheelPart::Up);
                    self.mouse(vec![out]);
                    self.repeating = Some(id);
                }
                self.fingers.push((id, held));
                return (part != WheelPart::Track).then_some(Command::StartRepeat(GLIDE_AFTER_MS));
            }
            Target::PadLeft => self.pad_button(Button::Left),
            Target::PadRight => self.pad_button(Button::Right),
        };
        self.fingers.push((id, held));
        None
    }

    /// The pointer appears where it was, but never on the keyboard.
    fn start_pointer(&mut self) {
        if !self.fingers.iter().any(|(_, h)| matches!(h, Held::Pad | Held::Wheel { .. })) {
            let (screen, keyboard) = self.areas();
            self.pointer = self.fence.start(input::pointer(), Some(self.pointer), screen, keyboard);
        }
        self.show_pointer();
    }

    /// Ends what scrolling with Ctrl, Shift or Alt has begun.
    fn end_scroll(&mut self) {
        if self.mods.active(Mod::Ctrl) {
            self.pad.stop_rolling(); // zooming ends with the fingers
        }
        if std::mem::take(&mut self.scroll_mods) {
            self.mods.end_key();
            Batch::default().mods(self.mods.sync(false)).send();
        }
    }

    fn pad_button(&mut self, b: Button) -> Held {
        self.mouse(vec![Out::Down(b)]);
        Held::PadButton(b)
    }

    fn key_down(&mut self, id: u32, index: usize, x: f32, y: f32, time: u32) -> Option<Command> {
        let placed = self.layout.keys[index];
        let key = placed.key;
        let action = match key.fn_action {
            Some(a) if self.mods.active(Mod::Fn) => a,
            _ => key.action,
        };
        self.fx.press(index, x, y, self.started.elapsed().as_secs_f64() * 1000.0);
        self.caption = None;
        if placed.zone == Zone::Bar && !key.name.is_empty() {
            self.say(key.name);
        }
        if let Action::Key(code @ vk::VOLUME_MUTE..=vk::MEDIA_PLAY) = action {
            // Nothing to do with what is being typed or selected.
            let shift = self.press(code);
            self.fingers.push((id, Held::Key { index, code, shift }));
            self.repeating = repeats(action).then_some(id);
            return self.repeating.map(|_| Command::StartRepeat(self.settings.repeat_delay_ms()));
        }
        if self.drafting() && !matches!(action, Action::Mod(_) | Action::Control(_)) {
            let command = self.draft_key(&key, action);
            self.fingers.push((id, Held::Draft { index, action }));
            self.repeating = (repeats(action) && command.is_none()).then_some(id);
            return command.or(self.repeating.map(|_| Command::StartRepeat(self.settings.repeat_delay_ms())));
        }
        self.flush_spaces();
        let held = match action {
            Action::Mod(which) => {
                self.mods.press(which, time);
                Held::Mod { index, which }
            }
            Action::Control(which) => Held::Control { index, which },
            Action::Select => {
                self.typing.forget();
                self.set_select(!self.select);
                Held::Done { index, again: None }
            }
            Action::Chord(keys) => {
                if key.char().is_none() {
                    self.typing.forget();
                } else {
                    self.follow(&key, 0, x, y); // a symbol on the Fn layer
                }
                if self.select {
                    self.set_select(false);
                }
                self.chord(keys);
                Held::Done { index, again: repeats(action).then_some(keys) }
            }
            Action::Key(vk::SPACE) if placed.zone == Zone::Keys => {
                Held::Space { index, slide: Slide::new(x, y, self.layout.scale), typed: false }
            }
            Action::Key(code) => {
                if self.select && !is_navigation(code) {
                    self.set_select(false);
                }
                if self.follow(&key, code, x, y) {
                    Held::Done { index, again: None }
                } else {
                    let shift = self.press(code);
                    Held::Key { index, code, shift }
                }
            }
        };
        let again = matches!(held, Held::Key { .. } | Held::Space { .. } | Held::Done { again: Some(_), .. }) && repeats(action);
        self.fingers.push((id, held));
        self.repeating = again.then_some(id);
        again.then_some(Command::StartRepeat(self.settings.repeat_delay_ms()))
    }

    pub fn finger_move(&mut self, id: u32, x: f32, y: f32, time: u32) -> Option<Command> {
        let now = self.now();
        let (sx, sy) = self.origin;
        let held = self.fingers.iter_mut().find(|(i, _)| *i == id).map(|(_, h)| h)?;
        match held {
            Held::Pad => {
                self.fx.trace(x, y, now);
                let outs = self.pad.motion(id, x, y, time);
                let command = self.gesture(&outs);
                self.mouse(outs);
                return command;
            }
            Held::Others { popup, .. } => _ = popup.slide(x, y),
            Held::Wheel { part: WheelPart::Track, y: at } => {
                *at = y;
                let outs = self.pad.strip_motion(y, time);
                self.mouse(outs.into_iter().collect());
            }
            Held::Page(touch) => {
                let touch = *touch;
                let touch = self.page_move(touch, x, y);
                if let Some((_, held)) = self.fingers.iter_mut().find(|(i, _)| *i == id) {
                    *held = Held::Page(touch);
                }
            }
            Held::Space { slide, typed: false, .. } => {
                let codes = slide.motion(x, y);
                if !codes.is_empty() {
                    self.typing.forget();
                }
                for code in codes {
                    self.tap(code);
                }
            }
            Held::Grip { dx, dy } if self.layout.mode == Mode::Mini => {
                return Some(Command::MoveTo(sx + x as i32 - *dx, sy + y as i32 - *dy));
            }
            Held::Resize { dx, dy } => return Some(Command::Resize((x + *dx) as i32, (y + *dy) as i32)),
            _ => {}
        }
        None
    }

    pub fn finger_up(&mut self, id: u32, x: f32, y: f32, time: u32, cancelled: bool) -> Option<Command> {
        let at = self.fingers.iter().position(|(i, _)| *i == id)?;
        let (_, held) = self.fingers.remove(at);
        if self.repeating == Some(id) {
            self.repeating = None;
        }
        if let Held::Key { index, .. } | Held::Space { index, .. } | Held::Done { index, .. } | Held::Others { index, .. } | Held::Mod { index, .. } | Held::Control { index, .. } | Held::Draft { index, .. } = &held {
            let now = self.now();
            self.fx.release(*index, now);
        }
        match held {
            Held::Key { code, shift, .. } => self.release(code, shift),
            Held::Others { popup, .. } => {
                if let Some(c) = popup.choice().filter(|_| !cancelled) {
                    self.typing.forget();
                    Batch::default().mods(self.mods.sync(false)).chord(&[vk::BACK]).character(c).send();
                }
            }
            Held::Space { slide, typed, .. } => {
                if !slide.sliding && !typed && !cancelled {
                    self.type_space();
                }
            }
            Held::Mod { which, .. } => {
                let tapped = self.mods.release(which, time) && !cancelled;
                let mut b = Batch::default();
                b.mods(self.mods.sync(false));
                if tapped {
                    b.chord(&[crate::input::mod_vk(which)]);
                }
                b.send();
            }
            Held::Control { index, which } if !cancelled && self.layout.hit(x, y) == Some(Target::Key(index)) => {
                return self.control(which);
            }
            Held::Suggestion(i) if !cancelled && self.layout.strip.contains(x, y) => {
                if let Some(e) = self.typing.pick(i, &mut self.settings, &self.layout) {
                    self.edit(e);
                }
            }
            Held::Page(touch) => return self.page_up(touch, x, y, cancelled),
            Held::Pad => {
                let outs = if cancelled { self.pad.cancel() } else { self.pad.up(id, time) };
                let command = self.gesture(&outs);
                self.mouse(outs);
                self.show_pointer();
                self.end_scroll();
                return command;
            }
            Held::Wheel { part, .. } => {
                if part == WheelPart::Track && !cancelled {
                    self.pad.strip_up(time);
                } else {
                    self.pad.stop_rolling();
                }
                self.show_pointer();
                self.end_scroll();
            }
            Held::PadButton(b) => self.mouse(vec![Out::Up(b)]),
            _ => {}
        }
        None
    }

    fn control(&mut self, c: Control) -> Option<Command> {
        let open = self.beside_open().then_some(if self.clips_open() { Control::Clipboard } else { Control::Commands });
        if open.is_some() && matches!(c, Control::Clipboard | Control::Commands | Control::Trackpad | Control::Mode(_)) {
            self.close_page();
            let back = c == Control::Trackpad && self.shown().on(Item::Trackpad);
            if Some(c) == open || back {
                return Some(Command::Swap);
            }
        }
        match c {
            Control::Hide => return Some(Command::Hide),
            Control::Mode(m) => return Some(Command::SetMode(m)),
            Control::Trackpad if self.pad_away => self.pad_back = true,
            Control::Trackpad if self.pad_back => self.pad_back = false,
            // The setup for this program stays as it is; this is for now.
            Control::Trackpad if self.settings.pad_for(self.suited).is_some() => self.pad_asked = Some(!self.wants_pad()),
            Control::Trackpad => {
                let on = self.settings.on(Item::Trackpad);
                self.settings.set(Item::Trackpad, !on as i32);
            }
            Control::Navigate => self.nav = !self.nav,
            Control::Settings => self.open_settings(Tab::Themes),
            Control::Clipboard if self.settings.on(Item::Clips) => {
                self.open_clips();
                return Some(Command::Swap);
            }
            Control::Clipboard => {
                self.chord(&[vk::LWIN, b'V' as u16]);
                return open.map(|_| Command::Swap);
            }
            Control::Commands => {
                self.open_commands();
                return Some(Command::Swap);
            }
        }
        Some(Command::Arrange)
    }

    /// Auto-repeat; returns false when the timer can stop.
    pub fn repeat(&mut self) -> bool {
        let Some(id) = self.repeating else { return false };
        if let Some(mut touch) = self.fingers.iter().find_map(|(i, h)| if let Held::Page(t) = h && *i == id { Some(*t) } else { None }) {
            let again = self.page_repeat(&mut touch);
            self.fingers.retain(|(i, _)| *i != id);
            self.fingers.push((id, Held::Page(touch)));
            return again;
        }
        let draft = |(i, h): &(u32, Held)| if let Held::Draft { index, action } = h && *i == id { Some((*index, *action)) } else { None };
        if let Some((index, action)) = self.fingers.iter().find_map(draft) {
            let key = self.layout.keys[index].key;
            self.draft_key(&key, action);
            return self.drafting();
        }
        if self.show_others(id) {
            return false;
        }
        match self.fingers.iter_mut().find(|(i, _)| *i == id).map(|(_, h)| h) {
            Some(Held::Key { code, .. }) => {
                let code = *code;
                Batch::default().key(code, PRESS).send();
                if !(vk::VOLUME_MUTE..=vk::MEDIA_PLAY).contains(&code) {
                    self.typing.forget();
                }
                true
            }
            Some(Held::Wheel { part, .. }) => {
                // From here on it moves with every frame.
                let up = *part == WheelPart::Up;
                self.pad.glide(up);
                false
            }
            Some(Held::Done { again: Some(keys), .. }) => {
                Batch::default().chord(keys).send();
                true
            }
            Some(Held::Space { slide, typed, .. }) if !slide.sliding => {
                *typed = true;
                self.type_space();
                true
            }
            _ => false,
        }
    }

    /// The key under this finger has been held for a while. If it has other characters they
    /// come up now; if not, or in a shortcut, it repeats.
    fn show_others(&mut self, id: u32) -> bool {
        let Some(at) = self.fingers.iter().position(|(i, _)| *i == id) else { return false };
        let Held::Key { index, code, shift } = self.fingers[at].1 else { return false };
        let k = self.layout.keys[index];
        if !self.settings.on(Item::Hold) || k.zone != Zone::Keys || self.shortcut() || self.mods.active(Mod::Fn) {
            return false;
        }
        let shifted = self.mods.active(Mod::Shift);
        let chars = others(&k.key, shifted, shifted != self.caps);
        if chars.is_empty() {
            return false;
        }
        self.release(code, shift);
        let popup = Popup::new(&chars, k.face, self.layout.width, self.layout.scale);
        self.fingers[at].1 = Held::Others { index, popup };
        true
    }

    pub fn pad_pending(&self) -> bool {
        self.pad.pending()
    }

    pub fn pad_tick(&mut self, now: u32) {
        let outs = self.pad.tick(now);
        self.mouse(outs);
    }

    /// Lets go of everything, so nothing stays stuck when the keyboard changes or goes away.
    pub fn release_all(&mut self) {
        let mut b = Batch::default();
        for (_, held) in std::mem::take(&mut self.fingers) {
            match held {
                Held::Key { code, shift, .. } => {
                    b.key(code, RELEASE);
                    if shift {
                        b.key(vk::SHIFT, RELEASE);
                    }
                }
                Held::PadButton(button) => {
                    b.mouse(Out::Up(button));
                }
                _ => {}
            }
        }
        b.send();
        self.repeating = None;
        self.scroll_mods = false;
        self.set_select(false);
        let outs = self.pad.cancel();
        self.mouse(outs);
        self.mods.reset();
        Batch::default().mods(self.mods.sync(false)).send();
    }

    // ---- painting --------------------------------------------------------

    /// `at` is where the window is on its monitor.
    pub fn paint(&mut self, hwnd: HWND, at: RECT) -> Result<()> {
        let (w, h) = (self.layout.width as u32, self.layout.height as u32);
        let now = self.now();
        self.fx.advance(now);
        if let Some(s) = self.page.as_mut().and_then(Page::scroll) {
            s.advance(now);
        }
        let open = self.large.as_ref().map(|(id, _)| id | LARGE);
        self.painter.forget_pictures(|n| Some(n) == open || self.clips.find(n).is_some());
        if self.target.is_none() {
            self.base = None;
            self.frost = None;
            self.painter.forget_brushes();
            self.target = Some(create_target(&self.painter, hwnd, w, h)?);
        }
        let target = self.target.clone().unwrap();
        let look = Look::of(&self.mods, self.caps);
        if !self.page_open() && self.base.as_ref().is_none_or(|(l, _)| *l != look) {
            unsafe {
                let off = target.CreateCompatibleRenderTarget(None, None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
                off.BeginDraw();
                self.painter.paint_base(&off, &self.layout, look)?;
                off.EndDraw(None, None)?;
                self.base = Some((look, off.GetBitmap()?));
            }
        }
        if self.frost.is_none()
            && self.painter.theme.style == Style::Frosted
            && let Some(b) = &self.wallpaper
        {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let size = D2D_SIZE_U { width: b.width, height: b.height };
            self.frost = Some(unsafe { target.CreateBitmap(size, Some(b.pixels.as_ptr().cast()), b.width * 4, &props)? });
        }
        let shrunk = |v: i32| v as f32 / SHRINK as f32;
        let part = D2D_RECT_F { left: shrunk(at.left), top: shrunk(at.top), right: shrunk(at.right), bottom: shrunk(at.bottom) };
        let frost = self.frost.as_ref().map(|b| (b, part));

        let button = |b| self.fingers.iter().any(|(_, h)| matches!(h, Held::PadButton(x) if *x == b));
        let contacts: Vec<_> = self.pad.contacts().collect();
        let live = Live {
            fx: &self.fx,
            mods: &self.mods,
            caps: self.caps,
            select: self.select,
            clips: self.clips_open(),
            commands: self.beside_open() && !self.clips_open(),
            contacts: &contacts,
            pad_left: button(Button::Left),
            pad_right: button(Button::Right),
            strip: (!self.typing.strip.is_empty()).then(|| Strip {
                words: &self.typing.strip,
                marked: self.typing.marked,
                pressed: self.fingers.iter().find_map(|(_, h)| match h {
                    Held::Suggestion(i) => Some(*i),
                    _ => None,
                }),
            }),
            caption: self.caption.or((!self.song.is_empty()).then_some(self.song.as_str())),
            popup: self.fingers.iter().find_map(|(_, h)| if let Held::Others { popup, .. } = h { Some(popup) } else { None }),
            wheel: self.fingers.iter().find_map(|(_, h)| if let Held::Wheel { part, y } = h { Some((*part, *y)) } else { None }),
        };
        let done = unsafe {
            target.BeginDraw();
            let drawn = match &self.page {
                Some(p) if self.page_open() => {
                    let all = Rect::new(0.0, 0.0, w as f32, h as f32);
                    self.painter.paint_background(&target, all, frost).and_then(|_| self.paint_page(&target, p))
                }
                page => {
                    let base = &self.base.as_ref().unwrap().1;
                    let beside = page.as_ref().filter(|_| !self.fx.leaving());
                    let keys = self.painter.paint_frame(&target, &self.layout, look, base, frost, &live);
                    keys.and_then(|_| beside.map_or(Ok(()), |p| self.paint_page(&target, p)))
                }
            };
            target.EndDraw(None, None).and(drawn)
        };
        if let Err(e) = &done
            && e.code() == D2DERR_RECREATE_TARGET
        {
            self.target = None; // the GPU was reset, e.g. after sleep; the caller repaints
        }
        done
    }
}

pub fn create_target(p: &Painter, hwnd: HWND, w: u32, h: u32) -> Result<ID2D1HwndRenderTarget> {
    // 96 DPI makes one Direct2D unit one pixel; scaling is done by the layout.
    // Premultiplied alpha is what lets the see-through themes show what is behind the window.
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    let window = D2D1_HWND_RENDER_TARGET_PROPERTIES {
        hwnd,
        pixelSize: D2D_SIZE_U { width: w, height: h },
        presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
    };
    unsafe { p.factory().CreateHwndRenderTarget(&props, &window) }
}
