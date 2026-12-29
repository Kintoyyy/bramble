//! The pages that take the place of the keys: settings, clipboard and theme editor.

use super::{App, Command};
use crate::clipboard::Told;
use crate::helper::Kind;
use crate::input::Batch;
use bramble::apps::Group;
use bramble::bar::{Bar, BarPage, BarTarget};
use bramble::clips::{Body, ClipPage, ClipTarget};
use bramble::commands::{self, CommandPage, CommandTarget, Draft, Field, MOST};
use bramble::editor::{EditTarget, Editor};
use bramble::gestures::{Gesture, GesturePage, Gestures, PadTarget};
use bramble::layout::{Action, Key, Mode, Rect, vk};
use bramble::mods::Mod;
use bramble::panel::{Button, Panel, PanelTarget};
use bramble::render::ClipView;
use bramble::scroll::Scroll;
use bramble::settings::{Item, Settings, Tab};
use bramble::theme::{ACCENTS, MAX_OWN, OwnTheme, ThemeId};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

/// Time for a remote computer to notice what is on the clipboard before it is told to paste.
const REMOTE_NOTICES: Duration = Duration::from_millis(180);
/// How far a finger goes, in 96-DPI units, before it means to scroll or slide.
const MEANT: f32 = 9.0;

pub enum Page {
    Settings(Panel),
    Clips(ClipPage),
    Editor(Editor),
    Bar(BarPage),
    Gestures(GesturePage),
    Commands(CommandPage),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PageTarget {
    Panel(PanelTarget),
    Clip(ClipTarget),
    Edit(EditTarget),
    Bar(BarTarget),
    Pad(PadTarget),
    Command(CommandTarget),
}

impl PageTarget {
    fn slides(self) -> bool {
        matches!(self, PageTarget::Panel(PanelTarget::Slide(_)) | PageTarget::Edit(EditTarget::Knob(_)))
    }
}

/// A finger on a page.
#[derive(Clone, Copy)]
pub struct Touch {
    pub target: Option<PageTarget>,
    from: (f32, f32),
    last_y: f32,
    way: Way,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// May still become a tap.
    Unclear,
    Scroll,
    Slide,
    /// A button of the action bar is on its way to another place.
    Drag,
    /// The button is held down and has done something already.
    Repeat,
}

impl Touch {
    pub fn new(target: Option<PageTarget>, x: f32, y: f32) -> Self {
        Self { target, from: (x, y), last_y: y, way: Way::Unclear }
    }

    /// Whether to show the button as pressed.
    pub fn pressing(&self) -> bool {
        !matches!(self.way, Way::Scroll | Way::Drag)
    }
}

/// Text that is typed key by key.
pub struct TypeOut {
    text: Arc<str>,
    at: usize,
}

impl Page {
    pub fn hit(&self, x: f32, y: f32) -> Option<PageTarget> {
        match self {
            Page::Settings(p) => p.hit(x, y).map(PageTarget::Panel),
            Page::Clips(p) => p.hit(x, y).map(PageTarget::Clip),
            Page::Editor(e) => e.hit(x, y).map(PageTarget::Edit),
            Page::Bar(p) => p.hit(x, y).map(PageTarget::Bar),
            Page::Gestures(p) => p.hit(x, y).map(PageTarget::Pad),
            Page::Commands(p) => p.hit(x, y).map(PageTarget::Command),
        }
    }

    pub fn scroll(&mut self) -> Option<&mut Scroll> {
        match self {
            Page::Settings(p) => Some(&mut p.scroll),
            Page::Clips(p) => Some(&mut p.scroll),
            Page::Bar(p) => Some(&mut p.scroll),
            Page::Gestures(p) => Some(&mut p.scroll),
            Page::Commands(p) => Some(&mut p.scroll),
            Page::Editor(_) => None,
        }
    }
}

impl App {
    fn size(&self) -> (f32, f32, f32) {
        (self.layout.width, self.layout.height, self.layout.scale)
    }

    pub fn open_settings(&mut self, tab: Tab) {
        self.status = None;
        // They may have been edited, added or removed by hand.
        self.own = Settings::themes_folder().map(|f| OwnTheme::load_all(&f)).unwrap_or_default();
        let (w, h, s) = self.size();
        let mut p = Panel::new(tab, self.own.len(), w, h, s);
        let mine = self.own.iter().position(|t| Some(&t.name) == self.settings.own_theme.as_ref());
        p.show_theme(mine.map_or(self.settings.get(Item::Theme), |i| ThemeId::ALL.len() + i));
        self.page = Some(Page::Settings(p));
    }

    pub fn open_clips(&mut self) {
        self.page = Some(Page::Clips(ClipPage::new(&self.clips, self.clip_area(), self.layout.scale)));
    }

    /// The clipboard takes the place of the trackpad for the time being, so the keys can stay.
    fn clip_area(&self) -> Rect {
        let (w, h, _) = self.size();
        self.layout.side.unwrap_or(Rect::new(0.0, 0.0, w, h))
    }

    pub fn clips_open(&self) -> bool {
        matches!(self.page, Some(Page::Clips(_)))
    }

    /// Whether the page that is open leaves the keys where they are.
    pub fn beside_open(&self) -> bool {
        matches!(self.page, Some(Page::Clips(_) | Page::Commands(_)))
    }

    /// Shows the action bar for these programs, to change it.
    pub fn open_bar(&mut self, group: Group) {
        self.status = None;
        let (w, h, s) = self.size();
        self.page = Some(Page::Bar(BarPage::new(group, self.settings.bar_of(group), w, h, s)));
    }

    /// The programs whose action bar is open.
    fn bar_group(&self) -> Group {
        if let Some(Page::Bar(p)) = &self.page { p.group } else { Group::Other }
    }

    /// Lays the open page out again, for a new size or because what it shows has changed.
    pub fn fit_page(&mut self) {
        let (w, h, s) = self.size();
        let area = self.clip_area();
        match &mut self.page {
            Some(Page::Settings(p)) => {
                let at = p.scroll.at;
                *p = Panel::new(p.tab, self.own.len(), w, h, s);
                p.scroll.at = at.min(p.scroll.max);
            }
            Some(Page::Clips(p)) => p.fit(&self.clips, area, s),
            Some(Page::Editor(e)) => e.fit(w, h, s),
            Some(Page::Bar(p)) => p.fit(self.settings.bar_of(p.group), w, h, s),
            Some(Page::Gestures(p)) => p.fit(w, h, s),
            Some(Page::Commands(p)) => p.fit(&self.saved, area, s),
            None => {}
        }
    }

    pub fn page_busy(&self) -> bool {
        match &self.page {
            Some(Page::Settings(p)) => p.scroll.busy(),
            Some(Page::Clips(p)) => p.scroll.busy(),
            Some(Page::Bar(p)) => p.scroll.busy(),
            Some(Page::Gestures(p)) => p.scroll.busy(),
            Some(Page::Commands(p)) => p.scroll.busy(),
            _ => false,
        }
    }

    // ---- fingers ---------------------------------------------------------

    pub fn page_down(&mut self, x: f32, y: f32) -> Option<Touch> {
        let now = self.now();
        let page = self.page.as_mut()?;
        let target = page.hit(x, y);
        let rolling = page.scroll().is_some_and(|s| {
            let rolling = s.busy();
            s.hold(now);
            rolling
        });
        // A finger that stops the rolling does not mean what happens to be under it.
        Some(Touch::new(target.filter(|_| !rolling), x, y))
    }

    pub fn page_move(&mut self, mut t: Touch, x: f32, y: f32) -> Touch {
        let now = self.now();
        let (dx, dy) = (x - t.from.0, y - t.from.1);
        if t.way == Way::Unclear && dx.hypot(dy) > MEANT * self.layout.scale {
            let slides = t.target.is_some_and(PageTarget::slides);
            let scrolls = self.page.as_mut().and_then(Page::scroll).is_some_and(|s| s.max > 0.0);
            // On the bar every direction moves the button; further down the page may have to scroll.
            let tool = if let Some(PageTarget::Bar(BarTarget::Tool(tool))) = t.target { Some(tool) } else { None };
            let bar = self.settings.bar_of(self.bar_group());
            match () {
                _ if tool.is_some_and(|t| bar.has(t) || !scrolls || dx.abs() > dy.abs()) => t.way = Way::Drag,
                _ if slides && (dx.abs() > dy.abs() || !scrolls) => t.way = Way::Slide,
                _ if scrolls && dy.abs() > dx.abs() => t.way = Way::Scroll,
                _ => {}
            }
        }
        match t.way {
            Way::Scroll => {
                if let Some(s) = self.page.as_mut().and_then(Page::scroll) {
                    s.drag(y - t.last_y, now);
                }
            }
            Way::Slide => self.slide(t.target, x),
            Way::Drag => self.drag_tool(t.target, x, y),
            _ => {}
        }
        t.last_y = y;
        t
    }

    pub fn page_up(&mut self, t: Touch, x: f32, y: f32, cancelled: bool) -> Option<Command> {
        let now = self.now();
        if let Some(s) = self.page.as_mut().and_then(Page::scroll) {
            s.release(now);
        }
        match t.way {
            Way::Scroll => None,
            Way::Drag => {
                if let Some(Page::Bar(p)) = &mut self.page {
                    p.lifted = None;
                }
                Some(Command::Refresh)
            }
            Way::Slide | Way::Repeat => self.settled(t.target?),
            Way::Unclear if cancelled || self.page.as_ref()?.hit(x, y) != t.target => None,
            Way::Unclear => match t.target? {
                PageTarget::Panel(p) => self.choose(p, x),
                PageTarget::Clip(c) => self.clip(c),
                PageTarget::Edit(e) => self.edit_theme(e, x),
                PageTarget::Bar(b) => self.change_bar(b),
                PageTarget::Pad(p) => self.change_gesture(p),
                PageTarget::Command(c) => self.command(c, x),
            },
        }
    }

    /// A button is being held down. Returns false if holding it does nothing.
    pub fn page_repeat(&mut self, t: &mut Touch) -> bool {
        let Some(PageTarget::Panel(PanelTarget::Nudge(item, up))) = t.target else { return false };
        if t.way == Way::Scroll {
            return false;
        }
        t.way = Way::Repeat;
        self.nudge(item, up);
        true
    }

    fn nudge(&mut self, item: Item, up: bool) {
        self.settings.set(item, item.spec().nudged(self.settings.value(item), up));
        self.preview();
    }

    fn slide(&mut self, target: Option<PageTarget>, x: f32) {
        match (target, &mut self.page) {
            (Some(PageTarget::Panel(PanelTarget::Slide(item))), Some(Page::Settings(p))) => {
                if let Some(part) = p.part(item, x) {
                    self.settings.set(item, item.spec().at_part(part));
                    self.preview();
                }
            }
            (Some(PageTarget::Edit(EditTarget::Knob(k))), Some(Page::Editor(e))) => e.slide(k, x),
            _ => {}
        }
    }

    /// Shows a change while the finger is still moving; `settled` does the rest.
    fn preview(&mut self) {
        self.painter.use_settings(&self.settings, &self.own);
        self.pad.feel = self.settings.feel();
    }

    /// A slider was let go.
    fn settled(&mut self, target: PageTarget) -> Option<Command> {
        match target {
            PageTarget::Panel(PanelTarget::Slide(item) | PanelTarget::Nudge(item, _)) => Some(Self::changed(item)),
            _ => None,
        }
    }

    fn changed(item: Item) -> Command {
        if item.moves_things() { Command::Arrange } else { Command::Refresh }
    }

    // ---- settings --------------------------------------------------------

    fn choose(&mut self, t: PanelTarget, x: f32) -> Option<Command> {
        self.status = None;
        match t {
            PanelTarget::Close => {
                self.page = None;
                Some(Command::Arrange)
            }
            PanelTarget::Tab(tab) => {
                self.open_settings(tab);
                None
            }
            PanelTarget::Flip(item) => {
                let on = self.settings.on(item);
                self.settings.set(item, !on as i32);
                Some(Self::changed(item))
            }
            PanelTarget::Choose(Item::Accent, i) => {
                self.settings.set(Item::Accent, i as i32);
                self.settings.theme_accent = false;
                // A theme of one's own has its own accent.
                let mine = self.own.iter_mut().find(|t| Some(&t.name) == self.settings.own_theme.as_ref());
                if let (Some(theme), Some(folder)) = (mine, Settings::themes_folder()) {
                    theme.recipe.accent = ACCENTS[i];
                    let _ = theme.save(&folder);
                }
                Some(Command::Refresh)
            }
            PanelTarget::Choose(item, i) => {
                self.settings.set(item, i as i32);
                Some(Self::changed(item))
            }
            PanelTarget::Slide(item) => {
                self.slide(Some(PageTarget::Panel(t)), x);
                Some(Self::changed(item))
            }
            PanelTarget::Nudge(item, up) => {
                self.nudge(item, up);
                Some(Self::changed(item))
            }
            PanelTarget::UseTheme(i) => {
                match ThemeId::ALL.get(i) {
                    Some(_) => {
                        self.settings.own_theme = None;
                        self.settings.theme_accent = true;
                        self.settings.set(Item::Theme, i as i32);
                    }
                    None => self.settings.own_theme = self.own.get(i - ThemeId::ALL.len()).map(|t| t.name.clone()),
                }
                Some(Command::Refresh)
            }
            PanelTarget::EditTheme(i) => {
                let (name, recipe, saved) = match ThemeId::ALL.get(i) {
                    // The built-in ones stay as they are.
                    Some(id) if self.own.len() < MAX_OWN => {
                        (OwnTheme::free_name(id.name(), &self.own), self.settings.built_in(*id).recipe(), false)
                    }
                    Some(_) => return None,
                    None => {
                        let mine = self.own.get(i - ThemeId::ALL.len())?;
                        (mine.name.clone(), mine.recipe, true)
                    }
                };
                self.open_editor(name, recipe, saved);
                None
            }
            PanelTarget::Button(Button::NewTheme) => {
                let from = self.settings.own_theme.clone().unwrap_or(self.settings.theme_id().name().into());
                let name = OwnTheme::free_name(&from, &self.own);
                self.open_editor(name, self.painter.theme.recipe(), false);
                None
            }
            PanelTarget::Button(Button::ThemeFolder) => Some(Command::ThemeFolder),
            PanelTarget::Button(Button::Website) => Some(Command::Website),
            PanelTarget::Button(Button::Bar) => {
                let apps = matches!(self.page, Some(Page::Settings(Panel { tab: Tab::Apps, .. })));
                self.open_bar(if apps { Group::Terminal } else { Group::Other });
                None
            }
            PanelTarget::Button(Button::Gestures) => {
                self.pick_gesture(None);
                None
            }
            PanelTarget::Button(Button::Commands) => {
                self.open_commands();
                Some(Command::Arrange)
            }
            PanelTarget::Button(Button::Forget) => {
                self.typing.words.forget();
                self.typing.save();
                self.settings.aim = Default::default();
                self.status = Some("Forgotten");
                Some(Command::Refresh)
            }
            PanelTarget::Button(Button::Reset) => {
                let old = std::mem::take(&mut self.settings);
                self.settings = Settings { mode: old.mode, aim: old.aim, installed: old.installed, media: old.media, ..Settings::default() };
                Some(Command::Arrange)
            }
        }
    }

    // ---- action bar ------------------------------------------------------

    /// Whoever changes the bar for some programs wants to have it there.
    fn use_own_bar(&mut self, group: Group) {
        if let Some([_, _, bar]) = group.items() {
            self.settings.set(bar, 1);
        }
    }

    fn change_bar(&mut self, t: BarTarget) -> Option<Command> {
        self.status = None;
        let group = self.bar_group();
        match t {
            BarTarget::Done => {
                self.page = None;
                return Some(Command::Arrange);
            }
            BarTarget::Group(g) => {
                self.open_bar(g);
                return None;
            }
            BarTarget::Reset => *self.settings.bar_mut(group) = group.bar(),
            BarTarget::Tool(t) if Bar::fixed(t) => self.status = Some("This one always stays, but you can drag it."),
            BarTarget::Tool(t) if self.settings.bar_of(group).has(t) => self.settings.bar_mut(group).take(t),
            BarTarget::Tool(t) => {
                if !self.settings.bar_mut(group).put(t, false, usize::MAX) {
                    self.status = Some("The bar is full. Remove a button first.");
                }
            }
        }
        self.use_own_bar(group);
        self.fit_page();
        Some(Command::Refresh)
    }

    /// The button goes where the finger is, and the others make room at once.
    fn drag_tool(&mut self, target: Option<PageTarget>, x: f32, y: f32) {
        let (Some(PageTarget::Bar(BarTarget::Tool(tool))), Some(Page::Bar(p))) = (target, &mut self.page) else { return };
        p.lifted = Some((tool, x, y));
        let group = p.group;
        let bar = self.settings.bar_mut(group);
        self.status = None;
        match p.place(tool, x, y) {
            Some((right, at)) => {
                if !bar.put(tool, right, at) {
                    self.status = Some("The bar is full. Remove a button first.");
                }
            }
            None if !Bar::fixed(tool) => bar.take(tool),
            None => {}
        }
        self.use_own_bar(group);
        self.fit_page();
    }

    // ---- trackpad shortcuts ----------------------------------------------

    /// Shows the list, or the choices for one of them.
    fn pick_gesture(&mut self, picking: Option<Gesture>) {
        let (w, h, s) = self.size();
        self.page = Some(Page::Gestures(GesturePage::new(picking, w, h, s)));
    }

    fn change_gesture(&mut self, t: PadTarget) -> Option<Command> {
        let Some(Page::Gestures(p)) = &self.page else { return None };
        let picking = p.picking;
        match t {
            PadTarget::Done => {
                self.open_settings(Tab::Trackpad);
                return None;
            }
            PadTarget::Windows => return Some(Command::TouchSettings),
            PadTarget::Gesture(g) => {
                self.pick_gesture(Some(g));
                return None;
            }
            PadTarget::Back => {
                self.pick_gesture(None);
                return None;
            }
            PadTarget::Does(does) => {
                self.settings.gestures.set(picking?, does);
                self.pick_gesture(None);
            }
            PadTarget::Swipe(i) => self.settings.set(Item::Swipe, i as i32),
            PadTarget::Reset => {
                self.settings.gestures = Gestures::default();
                self.settings.set(Item::Swipe, Settings::default().value(Item::Swipe));
            }
        }
        Some(Command::Refresh)
    }

    // ---- command keys ----------------------------------------------------

    pub fn open_commands(&mut self) {
        self.status = None;
        // The file may have been edited by hand.
        self.saved = Settings::commands_file().map(|f| commands::load(&f)).unwrap_or_default();
        self.page = Some(Page::Commands(CommandPage::new(&self.saved, self.clip_area(), self.layout.scale)));
    }

    fn keep_commands(&mut self) {
        let kept = Settings::commands_file().is_some_and(|f| commands::save(&self.saved, &f).is_ok());
        self.status = (!kept).then_some("Could not be saved");
    }

    fn draft(&mut self) -> Option<&mut Draft> {
        if let Some(Page::Commands(p)) = &mut self.page { p.draft.as_mut() } else { None }
    }

    /// Whether the keys fill in a command instead of typing.
    pub fn drafting(&self) -> bool {
        matches!(&self.page, Some(Page::Commands(p)) if p.draft.is_some())
    }

    fn command(&mut self, t: CommandTarget, x: f32) -> Option<Command> {
        let Some(Page::Commands(p)) = &mut self.page else { return None };
        let sure = p.draft.as_mut().is_some_and(|d| std::mem::take(&mut d.sure));
        let of = p.draft.as_ref().and_then(|d| d.of);
        self.status = None;
        match t {
            CommandTarget::Close => {
                self.close_page();
                return Some(Command::Swap);
            }
            CommandTarget::Run(i) => {
                let text = self.saved.get(i)?.text.as_str().into();
                self.typing.forget();
                if self.select {
                    self.set_select(false);
                }
                self.type_out = Some(TypeOut { text, at: 0 });
                return Some(Command::TypeOut);
            }
            CommandTarget::New if self.saved.len() >= MOST => self.status = Some("The list is full"),
            CommandTarget::New => p.draft = Some(Draft::new("")),
            CommandTarget::Edit(i) => p.draft = Some(Draft::of(i, self.saved.get(i)?)),
            CommandTarget::Cancel => p.draft = None,
            CommandTarget::Save => self.save_draft(),
            CommandTarget::Delete if sure => {
                p.draft = None;
                self.saved.remove(of?);
                self.keep_commands();
            }
            CommandTarget::Delete => p.draft.as_mut()?.sure = true,
            CommandTarget::Earlier | CommandTarget::Later => {
                let at = of?;
                let to = if t == CommandTarget::Later { at + 1 } else { at.checked_sub(1)? };
                if to < self.saved.len() {
                    p.draft.as_mut()?.of = Some(to);
                    self.saved.swap(at, to);
                    self.keep_commands();
                    self.status = self.status.or(Some("Moved"));
                }
            }
            CommandTarget::Field(field) => {
                let at = p.letter_at(field, x);
                let draft = p.draft.as_mut()?;
                draft.field = field;
                draft.place(at);
            }
            CommandTarget::Enter => {
                let draft = p.draft.as_mut()?;
                draft.enter = !draft.enter;
            }
        }
        self.typing.forget();
        self.fit_page();
        None
    }

    fn save_draft(&mut self) {
        let Some((of, done)) = self.draft().map(|d| (d.of, d.finished())) else { return };
        let Some(done) = done else {
            self.status = Some("Type a command first");
            if let Some(d) = self.draft() {
                d.go_to(Field::Text);
            }
            return;
        };
        match of {
            Some(i) => self.saved[i] = done,
            None => self.saved.push(done),
        }
        self.keep_commands();
        if let Some(Page::Commands(p)) = &mut self.page {
            p.draft = None;
        }
        self.fit_page();
    }

    /// A key while a command is being filled in.
    pub fn draft_key(&mut self, key: &Key, action: Action) -> Option<Command> {
        let typed = self.char_of(key).filter(|_| !self.shortcut());
        let paste = action == Action::Chord(&[vk::SHIFT, vk::INSERT]) || (self.mods.active(Mod::Ctrl) && action == Action::Key(b'V' as u16));
        self.mods.begin_key(); // spends a waiting Shift
        self.mods.end_key();
        Batch::default().mods(self.mods.sync(false)).send();
        self.status = None;
        if paste {
            let copied = self.clips.list.iter().find_map(|c| if let Body::Text(t) = &c.body { Some(t.clone()) } else { None });
            self.status = copied.is_none().then_some("Nothing copied yet");
            self.draft()?.insert(copied.as_deref().unwrap_or_default());
            return None;
        }
        let d = self.draft()?;
        d.sure = false;
        match (action, typed) {
            (Action::Key(vk::BACK), _) => d.backspace(),
            (Action::Key(vk::DELETE), _) => d.delete(),
            (Action::Key(vk::LEFT), _) => d.left(),
            (Action::Key(vk::RIGHT), _) => d.right(),
            (Action::Key(vk::HOME), _) => d.home(),
            (Action::Key(vk::END), _) => d.end(),
            (Action::Key(vk::SPACE), _) => d.insert(" "),
            (Action::Key(vk::TAB), _) => d.go_to(if d.field == Field::Name { Field::Text } else { Field::Name }),
            (Action::Key(vk::RETURN), _) if d.field == Field::Name => d.go_to(Field::Text),
            (Action::Key(vk::RETURN), _) => return self.command(CommandTarget::Save, 0.0),
            (Action::Key(vk::ESCAPE), _) => return self.command(CommandTarget::Cancel, 0.0),
            (_, Some((c, upper))) => d.insert(if upper { c.to_ascii_uppercase() } else { c }.encode_utf8(&mut [0; 4])),
            _ => {}
        }
        None
    }

    // ---- themes ----------------------------------------------------------

    fn open_editor(&mut self, name: String, recipe: bramble::theme::Recipe, saved: bool) {
        let (w, h, s) = self.size();
        self.page = Some(Page::Editor(Editor::new(name, recipe, saved, w, h, s)));
    }

    fn edit_theme(&mut self, t: EditTarget, x: f32) -> Option<Command> {
        let Some(Page::Editor(e)) = &mut self.page else { return None };
        let folder = Settings::themes_folder()?;
        match t {
            EditTarget::Part(p) => e.choose(p),
            EditTarget::Style(s) => e.recipe.style = s,
            EditTarget::Knob(k) => e.slide(k, x),
            EditTarget::Cancel => self.open_settings(Tab::Themes),
            EditTarget::Save => {
                let theme = OwnTheme { name: e.name.clone(), recipe: e.recipe };
                if theme.save(&folder).is_ok() {
                    self.settings.own_theme = Some(theme.name);
                }
                self.open_settings(Tab::Themes);
                return Some(Command::Refresh);
            }
            EditTarget::Delete => {
                OwnTheme::delete(&folder, &e.name);
                if self.settings.own_theme.as_ref() == Some(&e.name) {
                    self.settings.own_theme = None;
                }
                self.open_settings(Tab::Themes);
                return Some(Command::Refresh);
            }
        }
        None
    }

    // ---- clipboard -------------------------------------------------------

    fn clip(&mut self, t: ClipTarget) -> Option<Command> {
        let Some(Page::Clips(p)) = &mut self.page else { return None };
        let sure = std::mem::take(&mut p.sure);
        match t {
            ClipTarget::Close => {
                self.close_page();
                return Some(Command::Swap);
            }
            ClipTarget::Filter(f) => {
                p.filter = f;
                p.scroll = Scroll::default();
            }
            ClipTarget::Clear if sure => self.clips.clear(),
            ClipTarget::Clear => p.sure = true,
            ClipTarget::Back => {
                p.open = None;
                p.scroll = Scroll::default();
                self.large = None;
            }
            ClipTarget::Open(id) => {
                p.open = Some(id);
                p.scroll = Scroll::default();
                self.large = None;
                if let (Some(Body::Picture(b)), Some(c)) = (self.clips.find(id).map(|c| &c.body), &self.clipboard) {
                    c.enlarge(id, b.png.clone(), (p.body.w as u32, p.body.h as u32));
                }
            }
            ClipTarget::Paste(id) => {
                let wait = if self.typing.kind == Kind::Verbatim { REMOTE_NOTICES } else { Duration::ZERO };
                let body = self.clips.find(id)?.body.clone();
                self.clipboard.as_ref()?.place(body, wait);
            }
            ClipTarget::TypeOut(id) => {
                if let Body::Text(text) = &self.clips.find(id)?.body {
                    self.type_out = Some(TypeOut { text: text.clone(), at: 0 });
                    return Some(Command::TypeOut);
                }
            }
            ClipTarget::Pin(id) => self.pin(id),
            ClipTarget::Delete(id) => {
                let clip = self.clips.remove(id)?;
                if let (Some(file), Some(c)) = (clip.file, &self.clipboard) {
                    c.forget(file);
                }
                p.scroll = Scroll::default();
            }
        }
        self.fit_page();
        None
    }

    fn pin(&mut self, id: u64) {
        let (Some(clip), Some(clipboard)) = (self.clips.find_mut(id), &self.clipboard) else { return };
        if let Some(file) = clip.file.take() {
            clipboard.forget(file);
        } else if let Some(folder) = Settings::clips_folder() {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
            let file = folder.join(format!("{now}-{id}.{}", if clip.body.is_picture() { "png" } else { "txt" }));
            clipboard.keep(file.clone(), clip.body.clone());
            clip.file = Some(file);
        }
    }

    /// Something happened on the clipboard.
    pub fn clipboard_news(&mut self) -> Option<Command> {
        let mut command = None;
        while let Some(told) = self.clipboard.as_ref().and_then(|c| c.news.try_recv().ok()) {
            match told {
                Told::Copied(body) => self.clips.add(body, self.settings.get(Item::ClipCount)),
                Told::Kept(kept) => self.clips.restore(kept),
                Told::Placed { picture } => {
                    self.typing.forget();
                    // Terminals paste with Shift+Insert; pictures only go with Ctrl+V.
                    self.chord(if picture { &[vk::CONTROL, b'V' as u16] } else { &[vk::SHIFT, vk::INSERT] });
                    if self.settings.on(Item::ClipClose) && self.clips_open() {
                        self.close_page();
                        command = Some(Command::Swap);
                    }
                }
                Told::Large { id, pixels } => {
                    self.painter.forget_pictures(|n| n != id | bramble::render::LARGE);
                    self.large = Some((id, pixels));
                }
            }
        }
        if matches!(self.page, Some(Page::Clips(_))) {
            self.fit_page();
        }
        command
    }

    /// Types the next character. Returns false when done.
    pub fn type_next(&mut self) -> bool {
        let Some(t) = &mut self.type_out else { return false };
        let Some(c) = t.text[t.at..].chars().next() else {
            self.type_out = None;
            return false;
        };
        t.at += c.len_utf8();
        if c != '\r' {
            Batch::default().character(c).send();
        }
        true
    }

    // ---- painting --------------------------------------------------------

    pub fn paint_page(&self, rt: &ID2D1RenderTarget, page: &Page) -> Result<()> {
        let pressed = self.touches().find(Touch::pressing).and_then(|t| t.target);
        match page {
            Page::Settings(p) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Panel(t) = t { Some(t) } else { None });
                self.painter.paint_panel(rt, p, &self.settings, &self.own, pressed, self.status)
            }
            Page::Clips(p) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Clip(t) = t { Some(t) } else { None });
                let view = ClipView {
                    page: p,
                    clips: &self.clips,
                    pressed,
                    large: self.large.as_ref().filter(|(id, _)| Some(*id) == p.open).map(|(_, pixels)| pixels),
                    typing: self.type_out.is_some(),
                    on: self.settings.on(Item::Clips),
                };
                self.painter.paint_clips(rt, &view)
            }
            Page::Editor(e) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Edit(t) = t { Some(t) } else { None });
                self.painter.paint_editor(rt, e, pressed)
            }
            Page::Bar(p) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Bar(t) = t { Some(t) } else { None });
                self.painter.paint_bar_page(rt, p, pressed, self.status)
            }
            Page::Gestures(p) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Pad(t) = t { Some(t) } else { None });
                self.painter.paint_gestures(rt, p, &self.settings, pressed)
            }
            Page::Commands(p) => {
                let pressed = pressed.and_then(|t| if let PageTarget::Command(t) = t { Some(t) } else { None });
                self.painter.paint_commands(rt, p, &self.saved, pressed, self.status)
            }
        }
    }

    /// Whether the window has to be larger than the mini keyboard is.
    pub fn needs_room(&self) -> bool {
        self.page_open() && self.settings.mode == Mode::Mini
    }
}
