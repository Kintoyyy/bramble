//! Shortcuts on the trackpad: what fingers can do there besides moving the pointer and
//! scrolling, and the page where each of them gets something to do.

use crate::bar::grid;
use crate::layout::{Rect, TOOLS};
use crate::panel::{Panel, Row};
use crate::scroll::Scroll;
use crate::settings::Item;
use crate::trackpad::Button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Hold,
    TwoTap,
    TwoHold,
    LeftCorner,
    RightCorner,
    ThreeTap,
    ThreeUp,
    ThreeDown,
    ThreeLeft,
    ThreeRight,
}

impl Gesture {
    pub const ALL: [Gesture; 10] = [
        Gesture::Hold,
        Gesture::TwoTap,
        Gesture::TwoHold,
        Gesture::LeftCorner,
        Gesture::RightCorner,
        Gesture::ThreeTap,
        Gesture::ThreeUp,
        Gesture::ThreeDown,
        Gesture::ThreeLeft,
        Gesture::ThreeRight,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Gesture::Hold => "Hold still, then lift",
            Gesture::TwoTap => "Tap with two fingers",
            Gesture::TwoHold => "Hold two fingers still",
            Gesture::LeftCorner => "Tap the top left corner",
            Gesture::RightCorner => "Tap the top right corner",
            Gesture::ThreeTap => "Tap with three fingers",
            Gesture::ThreeUp => "Three fingers up",
            Gesture::ThreeDown => "Three fingers down",
            Gesture::ThreeLeft => "Three fingers left",
            Gesture::ThreeRight => "Three fingers right",
        }
    }

    /// Name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Gesture::Hold => "gesture_hold",
            Gesture::TwoTap => "gesture_two_tap",
            Gesture::TwoHold => "gesture_two_hold",
            Gesture::LeftCorner => "gesture_left_corner",
            Gesture::RightCorner => "gesture_right_corner",
            Gesture::ThreeTap => "gesture_three_tap",
            Gesture::ThreeUp => "gesture_three_up",
            Gesture::ThreeDown => "gesture_three_down",
            Gesture::ThreeLeft => "gesture_three_left",
            Gesture::ThreeRight => "gesture_three_right",
        }
    }

    /// What it does until someone changes that. Three fingers do what they do in Windows.
    fn usual(self) -> Does {
        match self {
            Gesture::Hold | Gesture::TwoTap => Does::Click(Button::Right),
            Gesture::ThreeTap => Does::Click(Button::Middle),
            Gesture::ThreeUp => Does::tool("task_view"),
            Gesture::ThreeDown => Does::tool("desktop"),
            Gesture::ThreeLeft | Gesture::ThreeRight => Does::tool("switch_app"),
            // A tap there is a click until someone wants something else.
            Gesture::TwoHold | Gesture::LeftCorner | Gesture::RightCorner => Does::Nothing,
        }
    }
}

/// What a gesture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Nothing,
    Click(Button),
    /// The same as this button of the action bar, by its place in `TOOLS`.
    Tool(u8),
}

impl Does {
    /// Everything but the buttons of the action bar.
    const MOUSE: [(Does, &'static str); 3] =
        [(Does::Nothing, "nothing"), (Does::Click(Button::Right), "right_click"), (Does::Click(Button::Middle), "middle_click")];

    fn tool(name: &str) -> Does {
        TOOLS.iter().position(|t| t.0 == name).map_or(Does::Nothing, |i| Does::Tool(i as u8))
    }

    pub fn write(self) -> &'static str {
        match self {
            Does::Tool(t) => TOOLS[t as usize].0,
            _ => Self::MOUSE.iter().find(|m| m.0 == self).map_or("nothing", |m| m.1),
        }
    }

    pub fn read(name: &str) -> Option<Does> {
        let mouse = Self::MOUSE.iter().find(|m| m.1 == name).map(|m| m.0);
        mouse.or_else(|| Some(Self::tool(name)).filter(|d| *d != Does::Nothing))
    }

    pub fn title(self) -> &'static str {
        match self {
            Does::Nothing => "Nothing",
            Does::Click(Button::Left) => "Click",
            Does::Click(Button::Right) => "Right-click",
            Does::Click(Button::Middle) => "Middle click",
            Does::Tool(t) => TOOLS[t as usize].1.name,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gestures([Does; Gesture::ALL.len()]);

impl Default for Gestures {
    fn default() -> Self {
        Self(Gesture::ALL.map(Gesture::usual))
    }
}

impl Gestures {
    pub fn get(&self, g: Gesture) -> Does {
        self.0[g as usize]
    }

    pub fn set(&mut self, g: Gesture, does: Does) {
        self.0[g as usize] = does;
    }

    /// Those that someone has changed.
    pub fn changed(&self) -> impl Iterator<Item = (Gesture, Does)> + '_ {
        Gesture::ALL.into_iter().map(|g| (g, self.get(g))).filter(|(g, does)| *does != g.usual())
    }

    /// Whether the left and the right corner do something other than click.
    pub fn corners(&self) -> [bool; 2] {
        [Gesture::LeftCorner, Gesture::RightCorner].map(|g| self.get(g) != Does::Nothing)
    }
}

// ---- the page ------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadTarget {
    Done,
    Reset,
    /// From the choices back to the list.
    Back,
    Gesture(Gesture),
    Does(Does),
    /// What two fingers do sideways.
    Swipe(usize),
    /// Windows' own settings for touch.
    Windows,
}

/// A list of all gestures or, once one of them is tapped, everything it could do. What is below
/// the header is where it is before scrolling.
#[derive(Clone, Debug)]
pub struct GesturePage {
    pub scale: f32,
    pub picking: Option<Gesture>,
    pub title: Rect,
    pub hint: Rect,
    pub back: Rect,
    pub reset: Rect,
    pub done: Rect,
    pub body: Rect,
    pub scroll: Scroll,
    pub rows: Vec<(Gesture, Rect)>,
    pub swipe: Row,
    /// A word about three fingers, and the button that belongs to it.
    pub note: Rect,
    pub windows: Rect,
    pub headings: Vec<(&'static str, Rect)>,
    pub choices: Vec<(Does, Rect)>,
}

impl GesturePage {
    pub fn new(picking: Option<Gesture>, w: f32, h: f32, scale: f32) -> Self {
        let px = |d: f32| (d * scale).round();
        let (side, head) = (px(12.0), px(56.0));
        let done = Rect::new(w - side - px(104.0), px(6.0), px(104.0), head - px(12.0));
        let reset = Rect { x: done.x - px(112.0), ..done };
        let back = Rect::new(side, px(6.0), px(52.0), head - px(12.0));
        let title_x = if picking.is_some() { back.right() + px(4.0) } else { side + px(6.0) };
        let title = Rect { x: title_x, w: px(if picking.is_some() { 260.0 } else { 190.0 }), ..done };
        let hint_end = if picking.is_some() { w - side } else { reset.x };
        let hint = Rect { x: title.right(), w: (hint_end - title.right()).max(0.0), ..title };
        let body = Rect::new(side, head, w - 2.0 * side, h - head - px(8.0));
        let mut p = Self {
            scale,
            picking,
            title,
            hint,
            back,
            reset,
            done,
            body,
            scroll: Scroll::default(),
            rows: Vec::new(),
            swipe: Panel::row(Item::Swipe, Rect::default(), scale),
            note: Rect::default(),
            windows: Rect::default(),
            headings: Vec::new(),
            choices: Vec::new(),
        };
        if picking.is_some() { p.arrange_choices() } else { p.arrange_list() }
        p
    }

    fn arrange_list(&mut self) {
        let px = |d: f32| (d * self.scale).round();
        let (b, between, gap) = (self.body, px(12.0), px(3.0));
        let columns = if b.w / self.scale > 1000.0 { 2 } else { 1 };
        // One more for what two fingers do sideways, and one for the note.
        let per_column = (Gesture::ALL.len() + 2).div_ceil(columns);
        let row_h = ((b.h + gap) / per_column as f32).floor().clamp(px(50.0), px(64.0));
        let column_w = ((b.w - between * (columns - 1) as f32) / columns as f32).floor();
        let mut cards = (0..per_column * columns).map(|i| {
            let (column, row) = (i / per_column, i % per_column);
            Rect::new(b.x + (column_w + between) * column as f32, b.y + row_h * row as f32, column_w, row_h - gap)
        });
        let three = Gesture::ThreeTap as usize;
        let mut rows = |list: &[Gesture]| list.iter().map(|g| (*g, cards.next().unwrap())).collect::<Vec<_>>();
        self.rows = rows(&Gesture::ALL[..three]);
        let last = rows(&[Gesture::Hold])[0].1;
        self.rows.extend(rows(&Gesture::ALL[three..]));
        self.note = rows(&[Gesture::Hold])[0].1;
        self.swipe = Panel::row(Item::Swipe, last, self.scale);
        let button = px(176.0).min(self.note.w * 0.4);
        self.windows = Rect { x: self.note.right() - button - px(8.0), w: button, ..self.note };
        self.scroll.limit(row_h * per_column as f32 - gap - b.h);
    }

    fn arrange_choices(&mut self) {
        let px = |d: f32| (d * self.scale).round();
        let b = self.body;
        let (label, gap) = (px(26.0), px(8.0));
        let mouse: Vec<Does> = Does::MOUSE.iter().map(|m| m.0).collect();
        let tools: Vec<Does> = (0..TOOLS.len() as u8).map(Does::Tool).collect();
        let mut y = b.y;
        for (heading, list) in [("Mouse", mouse), ("Buttons of the action bar", tools)] {
            self.headings.push((heading, Rect::new(b.x, y, b.w, label)));
            y += label;
            let (cells, high) = grid(list.len(), b, y, 84.0, self.scale);
            self.choices.extend(list.into_iter().zip(cells));
            y += high + gap;
        }
        self.scroll.limit(y - gap - b.bottom());
    }

    /// Lays it out again, for a new size or to show the choices.
    pub fn fit(&mut self, w: f32, h: f32, scale: f32) {
        let at = self.scroll.clone();
        *self = Self::new(self.picking, w, h, scale);
        let max = self.scroll.max;
        self.scroll = at;
        self.scroll.limit(max);
    }

    /// Whether a card is the first or the last one of its column.
    pub fn ends(&self, card: Rect) -> (bool, bool) {
        let mut column = self.rows.iter().map(|r| r.1).chain([self.swipe.card, self.note]).filter(|r| r.x == card.x);
        (column.clone().all(|r| r.y >= card.y), column.all(|r| r.y <= card.y))
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<PadTarget> {
        if self.picking.is_some() {
            if self.back.contains(x, y) {
                return Some(PadTarget::Back);
            }
        } else if self.done.contains(x, y) {
            return Some(PadTarget::Done);
        } else if self.reset.contains(x, y) {
            return Some(PadTarget::Reset);
        }
        if !self.body.contains(x, y) {
            return None;
        }
        let y = y + self.scroll.at.round();
        let choice = self.choices.iter().find(|(_, r)| r.contains(x, y)).map(|(d, _)| PadTarget::Does(*d));
        let row = || self.rows.iter().find(|(_, r)| r.contains(x, y)).map(|(g, _)| PadTarget::Gesture(*g));
        let swipe = || self.swipe.choices.iter().position(|r| r.contains(x, y)).map(PadTarget::Swipe);
        let windows = || self.windows.contains(x, y).then_some(PadTarget::Windows);
        choice.or_else(row).or_else(swipe).or_else(windows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 5] = [(1600.0, 510.0), (2560.0, 508.0), (850.0, 650.0), (1600.0, 380.0), (1600.0, 1100.0)];

    #[test]
    fn gestures_are_in_order_and_have_names() {
        for (i, g) in Gesture::ALL.into_iter().enumerate() {
            assert_eq!(g as usize, i);
            assert_eq!(Does::read(g.usual().write()), Some(g.usual()), "{g:?}");
        }
        for t in 0..TOOLS.len() as u8 {
            assert_eq!(Does::read(Does::Tool(t).write()), Some(Does::Tool(t)));
        }
        assert_eq!(Does::read("nothing"), Some(Does::Nothing));
        assert_eq!(Does::read("fly"), None);
        assert_ne!(Gesture::ThreeUp.usual(), Does::Nothing, "the tools it needs exist");
    }

    #[test]
    fn everything_can_be_touched() {
        for (w, h) in SIZES {
            let mut p = GesturePage::new(None, w, h, 1.25);
            let targets: Vec<_> = p
                .rows
                .iter()
                .map(|(g, r)| (PadTarget::Gesture(*g), *r))
                .chain(p.swipe.choices.iter().enumerate().map(|(i, r)| (PadTarget::Swipe(i), *r)))
                .chain([(PadTarget::Windows, p.windows)])
                .collect();
            assert_eq!(targets.len(), Gesture::ALL.len() + 4);
            let check = |p: &mut GesturePage, t: PadTarget, r: Rect| {
                assert!(r.w / 10.8 >= 7.0 && r.h / 10.8 >= 5.3, "{t:?} is {r:?} at {w}x{h}");
                p.scroll.at = (r.bottom() - p.body.bottom()).clamp(0.0, p.scroll.max).ceil();
                let (x, y) = r.center();
                assert_eq!(p.hit(x, y - p.scroll.at), Some(t), "at {w}x{h}");
            };
            for (t, r) in targets {
                check(&mut p, t, r);
            }
            let mut p = GesturePage::new(Some(Gesture::Hold), w, h, 1.25);
            assert_eq!(p.choices.len(), TOOLS.len() + 3);
            for (d, r) in p.choices.clone() {
                check(&mut p, PadTarget::Does(d), r);
            }
            let (x, y) = p.back.center();
            assert_eq!(p.hit(x, y), Some(PadTarget::Back));
            assert!(p.title.x >= p.back.right());
        }
    }

    #[test]
    fn the_usual_size_needs_no_scrolling() {
        assert_eq!(GesturePage::new(None, 1600.0, 510.0, 1.25).scroll.max, 0.0);
    }
}
