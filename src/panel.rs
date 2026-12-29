//! Geometry of the settings screen, which takes the place of the keys while it is open.
//! What it shows comes straight from `settings::SPECS`. Pages that are too long scroll.

use crate::about;
use crate::layout::Rect;
use crate::scroll::Scroll;
use crate::settings::{Item, Kind, SPECS, Tab};
use crate::theme::{MAX_OWN, ThemeId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    NewTheme,
    ThemeFolder,
    Forget,
    Reset,
    Website,
    Bar,
    Gestures,
    Commands,
}

impl Button {
    pub fn title(self) -> &'static str {
        match self {
            Button::NewTheme => "New theme",
            Button::ThemeFolder => "Theme files",
            Button::Forget => "Forget what I typed",
            Button::Reset => "Reset all settings",
            Button::Website => "Source code on GitHub",
            Button::Bar => "Customize action bar",
            Button::Gestures => "Trackpad shortcuts",
            Button::Commands => "Command keys",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelTarget {
    Close,
    Tab(Tab),
    Choose(Item, usize),
    /// Flips an on/off setting.
    Flip(Item),
    /// The track of a slider.
    Slide(Item),
    /// The buttons at its ends; true is up.
    Nudge(Item, bool),
    Button(Button),
    /// Built-in themes come first, then the user's own.
    UseTheme(usize),
    EditTheme(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Slider {
    pub value: Rect,
    pub less: Rect,
    pub track: Rect,
    pub more: Rect,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub item: Item,
    pub card: Rect,
    pub title: Rect,
    /// One per option; empty for on/off settings and sliders.
    pub choices: Vec<Rect>,
    pub switch: Option<Rect>,
    pub slider: Option<Slider>,
}

/// Something to read.
#[derive(Clone, Debug)]
pub struct Note {
    pub title: &'static str,
    pub text: &'static str,
    /// Legal texts have fixed lines, and tables in them.
    pub legal: bool,
    pub card: Rect,
}

impl Note {
    /// In 96-DPI units: the size of its letters and how far its lines are apart.
    pub fn sizes(&self) -> (f32, f32) {
        if self.legal { (12.0, 17.0) } else { (14.5, 24.0) }
    }

    /// Where its first line starts.
    pub fn first_line(&self, scale: f32) -> (f32, f32) {
        (self.card.x + 16.0 * scale, self.card.y + 46.0 * scale)
    }

    fn height(&self) -> f32 {
        46.0 + self.text.lines().count() as f32 * self.sizes().1 + 14.0
    }
}

/// Everything below the tabs is where it is before scrolling.
#[derive(Clone, Debug)]
pub struct Panel {
    pub tab: Tab,
    pub scale: f32,
    pub tabs: Vec<(Tab, Rect)>,
    pub close: Rect,
    pub body: Rect,
    pub scroll: Scroll,
    pub rows: Vec<Row>,
    pub themes: Vec<Rect>,
    pub buttons: Vec<(Button, Rect)>,
    pub notes: Vec<Note>,
}

/// The floating keyboard grows to at least this while a page is open.
pub const MIN_SIZE: (f32, f32) = (680.0, 520.0);

impl Panel {
    /// `own` is how many themes the user has made.
    pub fn new(tab: Tab, own: usize, w: f32, h: f32, scale: f32) -> Self {
        let px = |d: f32| (d * scale).round();
        let side = px(12.0);
        let head = px(56.0);
        let close = Rect::new(w - side - px(52.0), px(6.0), px(52.0), head - px(12.0));
        let tab_w = px(140.0).min(((close.x - side * 2.0) / Tab::ALL.len() as f32).floor());
        let tabs = Tab::ALL
            .into_iter()
            .enumerate()
            .map(|(i, t)| (t, Rect::new(side + tab_w * i as f32, px(6.0), tab_w - px(4.0), head - px(12.0))))
            .collect();
        let body = Rect::new(side, head, w - 2.0 * side, h - head - px(8.0));
        let mut p = Self {
            tab,
            scale,
            tabs,
            close,
            body,
            scroll: Scroll::default(),
            rows: Vec::new(),
            themes: Vec::new(),
            buttons: Vec::new(),
            notes: Vec::new(),
        };
        match tab {
            Tab::Themes => p.arrange_themes(own),
            Tab::About => p.arrange_about(),
            _ => p.arrange_rows(),
        }
        p
    }

    fn arrange_about(&mut self) {
        let px = |d: f32| (d * self.scale).round();
        let (b, between, gap) = (self.body, px(12.0), px(3.0));
        // A legal line is about 550 units wide.
        let columns = if b.w / self.scale >= 1180.0 { 2 } else { 1 };
        let w = ((b.w - between * (columns - 1) as f32) / columns as f32).floor();
        let mut y = [b.y; 2];
        let mut card = |column: usize, h: f32| {
            let column = column.min(columns - 1);
            let r = Rect::new(b.x + (w + between) * column as f32, y[column], w, px(h));
            y[column] += px(h) + gap;
            r
        };
        let mut note = |column, title, text, legal, card: &mut dyn FnMut(usize, f32) -> Rect| {
            let mut n = Note { title, text, legal, card: Rect::new(0.0, 0.0, 0.0, 0.0) };
            n.card = card(column, n.height());
            self.notes.push(n);
        };
        note(0, about::NAME, about::SUMMARY, false, &mut card);
        self.buttons = vec![(Button::Website, card(0, 60.0))];
        note(0, "License", about::LICENSE, true, &mut card);
        note(1, "Credits", about::CREDITS, true, &mut card);
        self.scroll.limit(y[0].max(y[1]) - gap - b.bottom());
    }

    fn arrange_themes(&mut self, own: usize) {
        let px = |d: f32| (d * self.scale).round();
        let (all, gap) = (self.body, px(8.0));
        let first = Rect { h: px(48.0), ..all };
        self.rows = vec![Self::row(Item::Behind, first, self.scale)];
        let b = Rect { y: first.bottom() + gap, h: all.h - first.h - gap, ..all };
        let columns = ((b.w / self.scale / 172.0) as usize).max(3);
        let w = ((b.w - gap * (columns - 1) as f32) / columns as f32).floor();
        let count = ThemeId::ALL.len() + own;
        let new = (own < MAX_OWN).then_some(Button::NewTheme);
        let rows = (count + 1 + new.iter().len()).div_ceil(columns) as f32;
        let (low, high) = (px(88.0), px(168.0));
        let mut h = ((b.h + gap) / rows - gap).floor();
        if h < low {
            // Not all of them fit: half a row at the bottom shows that there are more.
            let shown = (((b.h + gap) / (low + gap)).floor() - 0.5).max(1.0);
            h = ((b.h + gap) / shown - gap).floor();
        }
        let h = h.clamp(low, high);
        let card = |i: usize| {
            let (column, row) = ((i % columns) as f32, (i / columns) as f32);
            Rect::new(b.x + (w + gap) * column, b.y + (h + gap) * row, w, h)
        };
        self.themes = (0..count).map(card).collect();
        self.buttons = new.into_iter().chain([Button::ThemeFolder]).enumerate().map(|(i, x)| (x, card(count + i))).collect();
        self.scroll.limit(rows * (h + gap) - gap - b.h);
    }

    fn arrange_rows(&mut self) {
        let px = |d: f32| (d * self.scale).round();
        // What two fingers do sideways is with the other shortcuts.
        let items: Vec<Item> = SPECS.iter().filter(|s| s.tab == self.tab && s.item != Item::Swipe).map(|s| s.item).collect();
        let actions: &[Button] = match self.tab {
            Tab::Keys => &[Button::Bar, Button::Commands],
            Tab::Typing => &[Button::Forget],
            Tab::Trackpad => &[Button::Gestures],
            Tab::Apps => &[Button::Bar],
            Tab::General => &[Button::Reset],
            _ => &[],
        };
        let (b, between, gap) = (self.body, px(12.0), px(3.0));
        let columns = if b.w / self.scale > 1000.0 { 2 } else { 1 };
        let per_column = (items.len() + actions.len()).div_ceil(columns);
        let row_h = ((b.h + gap) / per_column as f32).floor().clamp(px(46.0), px(64.0));
        let column_w = ((b.w - between * (columns - 1) as f32) / columns as f32).floor();
        let card = |i: usize| {
            let (column, row) = (i / per_column, i % per_column);
            Rect::new(b.x + (column_w + between) * column as f32, b.y + row_h * row as f32, column_w, row_h - gap)
        };
        self.rows = items.iter().enumerate().map(|(i, item)| Self::row(*item, card(i), self.scale)).collect();
        self.buttons = actions.iter().enumerate().map(|(i, b)| (*b, card(items.len() + i))).collect();
        self.scroll.limit(row_h * per_column as f32 - gap - b.h);
    }

    pub fn row(item: Item, card: Rect, scale: f32) -> Row {
        let px = |d: f32| (d * scale).round();
        let pad = px(14.0);
        let mut row = Row { item, card, title: card, choices: Vec::new(), switch: None, slider: None };
        let right = card.right() - pad;
        let left = match item.spec().kind {
            Kind::Choice(["Off", "On"]) => {
                let (w, h) = (px(52.0), px(32.0));
                row.switch = Some(Rect::new(right - w, (card.center().1 - h / 2.0).round(), w, h));
                right - w
            }
            Kind::Choice(options) => {
                let each = px(if item == Item::Accent { 48.0 } else { 92.0 });
                let w = (each * options.len() as f32).min(card.w * 0.66).round();
                let area = Rect { x: right - w, w, ..card };
                row.choices = (0..options.len()).map(|i| area.slice(i, options.len())).collect();
                area.x
            }
            Kind::Range { .. } => {
                let end = px(46.0);
                let more = Rect::new(card.right() - end - px(4.0), card.y, end, card.h);
                let w = (card.w * 0.34).round();
                let track = Rect::new(more.x - w, card.y, w, card.h);
                let less = Rect::new(track.x - end, card.y, end, card.h);
                let value = Rect::new(less.x - px(62.0), card.y, px(62.0), card.h);
                row.slider = Some(Slider { value, less, track, more });
                value.x
            }
        };
        row.title = Rect { x: card.x + pad, w: left - card.x - pad - px(6.0), ..card };
        row
    }

    /// Where the sample is on a theme's card.
    pub fn sample(card: Rect, s: f32) -> Rect {
        let edge = (6.0 * s).round();
        Rect::new(card.x + edge, card.y + edge, card.w - 2.0 * edge, card.h - edge - (44.0 * s).round())
    }

    pub fn edit(card: Rect, s: f32) -> Rect {
        let (w, h) = ((52.0 * s).round(), (44.0 * s).round());
        Rect::new(card.right() - w, card.bottom() - h, w, h)
    }

    /// Scrolls so that the card of this theme can be seen.
    pub fn show_theme(&mut self, i: usize) {
        if let Some(r) = self.themes.get(i) {
            self.scroll.at = self.scroll.at.max(r.bottom() - self.body.bottom()).clamp(0.0, self.scroll.max);
        }
    }

    /// Position on a slider's track, 0 to 1. The ends can be reached without hitting them.
    pub fn part(&self, item: Item, x: f32) -> Option<f32> {
        let track = self.rows.iter().find(|r| r.item == item)?.slider?.track;
        let track = Self::rail(track, self.scale);
        Some(((x - track.x) / track.w).clamp(0.0, 1.0))
    }

    /// The part of the track where the knob goes.
    pub fn rail(track: Rect, s: f32) -> Rect {
        Rect { x: track.x + 6.0 * s, w: track.w - 12.0 * s, ..track }
    }

    /// Whether a card is the first or the last one of its column.
    pub fn ends(&self, card: Rect) -> (bool, bool) {
        if self.tab == Tab::Themes {
            return (true, true); // the only one that is not a tile
        }
        let mut column = self.rows.iter().map(|r| r.card).chain(self.buttons.iter().map(|b| b.1)).chain(self.notes.iter().map(|n| n.card)).filter(|r| r.x == card.x);
        let first = column.clone().all(|r| r.y >= card.y);
        (first, column.all(|r| r.y <= card.y))
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<PanelTarget> {
        if self.close.contains(x, y) {
            return Some(PanelTarget::Close);
        }
        if let Some((t, _)) = self.tabs.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(PanelTarget::Tab(*t));
        }
        if !self.body.contains(x, y) {
            return None;
        }
        let y = y + self.scroll.at.round();
        if let Some((b, _)) = self.buttons.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(PanelTarget::Button(*b));
        }
        if let Some(i) = self.themes.iter().position(|r| r.contains(x, y)) {
            let edit = Self::edit(self.themes[i], self.scale).contains(x, y);
            return Some(if edit { PanelTarget::EditTheme(i) } else { PanelTarget::UseTheme(i) });
        }
        let row = self.rows.iter().find(|r| r.card.contains(x, y))?;
        if row.switch.is_some() {
            return Some(PanelTarget::Flip(row.item));
        }
        if let Some(s) = row.slider {
            return match () {
                _ if s.less.contains(x, y) => Some(PanelTarget::Nudge(row.item, false)),
                _ if x >= s.more.x => Some(PanelTarget::Nudge(row.item, true)),
                _ if s.track.contains(x, y) => Some(PanelTarget::Slide(row.item)),
                _ => None,
            };
        }
        let i = row.choices.iter().position(|r| r.contains(x, y))?;
        Some(PanelTarget::Choose(row.item, i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 5] = [(1600.0, 510.0), (1600.0, 380.0), (2560.0, 508.0), (850.0, 650.0), (1600.0, 1100.0)];

    /// Scrolls so that this rectangle shows, and returns its middle on screen.
    fn reach(p: &mut Panel, r: Rect) -> (f32, f32) {
        p.scroll.at = (r.bottom() - p.body.bottom()).clamp(0.0, p.scroll.max).ceil();
        let (x, y) = r.center();
        (x, y - p.scroll.at)
    }

    #[test]
    fn every_option_can_be_touched_at_every_size() {
        for (w, h) in SIZES {
            let mut seen = 0;
            for tab in Tab::ALL {
                let mut p = Panel::new(tab, 0, w, h, 1.25);
                assert!(p.tabs.last().unwrap().1.right() < p.close.x);
                for r in p.rows.clone() {
                    seen += 1;
                    let mut check = |at: Rect, expect: PanelTarget| {
                        assert!(at.w / 10.8 >= 4.9 && at.h / 10.8 >= 2.5, "{expect:?} is {at:?}");
                        let (x, y) = reach(&mut p, at);
                        assert_eq!(p.hit(x, y), Some(expect), "at {w}x{h}");
                    };
                    assert!(r.title.w >= 120.0 * 1.25, "{:?} has no room for its name at {w}", r.item);
                    assert!(r.card.h >= 42.0 * 1.25, "{:?} is only {} high at {w}x{h}", r.item, r.card.h);
                    if let Some(s) = r.switch {
                        check(s, PanelTarget::Flip(r.item));
                    }
                    for (i, c) in r.choices.iter().enumerate() {
                        check(*c, PanelTarget::Choose(r.item, i));
                    }
                    if let Some(s) = r.slider {
                        check(s.less, PanelTarget::Nudge(r.item, false));
                        check(s.track, PanelTarget::Slide(r.item));
                        check(s.more, PanelTarget::Nudge(r.item, true));
                        assert!(s.track.w / 10.8 > 20.0, "{:?} is too short to aim", r.item);
                    }
                }
                for (b, r) in p.buttons.clone() {
                    let (x, y) = reach(&mut p, r);
                    assert_eq!(p.hit(x, y), Some(PanelTarget::Button(b)));
                }
            }
            assert_eq!(seen, SPECS.len() - 2, "all but the theme and the swipe are a row on some tab");
        }
    }

    #[test]
    fn every_theme_can_be_used_and_edited() {
        for (w, h) in SIZES {
            let mut p = Panel::new(Tab::Themes, MAX_OWN, w, h, 1.25);
            assert_eq!(p.themes.len(), ThemeId::ALL.len() + MAX_OWN);
            assert!(!p.buttons.iter().any(|b| b.0 == Button::NewTheme), "there is no room for more");
            for (i, r) in p.themes.clone().into_iter().enumerate() {
                let (x, y) = reach(&mut p, Panel::sample(r, 1.25));
                assert_eq!(p.hit(x, y), Some(PanelTarget::UseTheme(i)));
                let (x, y) = reach(&mut p, Panel::edit(r, 1.25));
                assert_eq!(p.hit(x, y), Some(PanelTarget::EditTheme(i)));
                p.scroll.at = 0.0;
                p.show_theme(i);
                let shown = Rect { y: r.y - p.scroll.at, ..r };
                assert!(shown.y >= p.body.y - 1.0 && shown.bottom() <= p.body.bottom() + 1.0, "theme {i} at {w}x{h}");
            }
        }
    }

    #[test]
    fn everything_about_it_can_be_read() {
        for (w, h) in SIZES {
            let mut p = Panel::new(Tab::About, 0, w, h, 1.25);
            for n in p.notes.clone() {
                let (x, y) = n.first_line(1.25);
                let (size, line) = n.sizes();
                if n.legal {
                    // The letters are 0.586 times as wide as they are high.
                    assert!(x + about::LINE as f32 * 0.587 * (size * 1.25).round() <= n.card.right(), "{} at {w}x{h}", n.title);
                }
                let end = y + n.text.lines().count() as f32 * line * 1.25;
                assert!(end <= n.card.bottom(), "{} at {w}x{h}", n.title);
                p.scroll.at = p.scroll.max;
                assert!(n.card.bottom() - p.scroll.at <= p.body.bottom() + 1.0, "{} at {w}x{h}", n.title);
            }
            let (b, r) = p.buttons[0];
            let (x, y) = reach(&mut p, r);
            assert_eq!(p.hit(x, y), Some(PanelTarget::Button(b)));
        }
    }

    #[test]
    fn the_usual_size_needs_no_scrolling() {
        for tab in Tab::ALL.into_iter().filter(|t| *t != Tab::About) {
            let p = Panel::new(tab, 2, 1600.0, 510.0, 1.25);
            assert_eq!(p.scroll.max, 0.0, "{tab:?}");
        }
    }

    #[test]
    fn a_slider_reaches_both_ends() {
        let p = Panel::new(Tab::Trackpad, 0, 1600.0, 510.0, 1.25);
        let track = p.rows.iter().find(|r| r.item == Item::PointerSpeed).unwrap().slider.unwrap().track;
        assert_eq!(p.part(Item::PointerSpeed, track.x + 4.0), Some(0.0));
        assert_eq!(p.part(Item::PointerSpeed, track.right() - 4.0), Some(1.0));
        assert_eq!(p.part(Item::PointerSpeed, track.center().0), Some(0.5));
    }
}
