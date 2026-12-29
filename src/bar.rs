//! The action bar: which buttons are on it, and the page where that can be changed.
//!
//! Tools are known by their place in `layout::TOOLS`; the settings file uses their names.

use crate::apps::Group;
use crate::layout::{Rect, TOOLS};
use crate::scroll::Scroll;

/// More than this would be too small for a finger.
pub const MOST: usize = 24;
/// How many of `TOOLS` are on the left to begin with, and where those on the right end.
const LEFT: u8 = 12;
const RIGHT: u8 = 19;
/// Height of a button on the page, with its name.
const TILE_H: f32 = 66.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub left: Vec<u8>,
    pub right: Vec<u8>,
}

impl Default for Bar {
    fn default() -> Self {
        Self { left: (0..LEFT).collect(), right: (LEFT..RIGHT).collect() }
    }
}

impl Bar {
    /// Without these there would be no way back.
    pub fn fixed(tool: u8) -> bool {
        matches!(TOOLS[tool as usize].0, "settings" | "hide")
    }

    pub fn has(&self, tool: u8) -> bool {
        self.left.contains(&tool) || self.right.contains(&tool)
    }

    pub fn is_full(&self) -> bool {
        self.left.len() + self.right.len() >= MOST
    }

    /// Everything that is not on the bar.
    pub fn others(&self) -> Vec<u8> {
        (0..TOOLS.len() as u8).filter(|t| !self.has(*t)).collect()
    }

    pub fn take(&mut self, tool: u8) {
        self.left.retain(|t| *t != tool);
        self.right.retain(|t| *t != tool);
    }

    /// Moves a tool, wherever it is now. Returns false if there is no room for it.
    pub fn put(&mut self, tool: u8, right: bool, at: usize) -> bool {
        if !self.has(tool) && self.is_full() {
            return false;
        }
        self.take(tool);
        let side = if right { &mut self.right } else { &mut self.left };
        side.insert(at.min(side.len()), tool);
        true
    }

    pub fn write(side: &[u8]) -> String {
        side.iter().map(|t| TOOLS[*t as usize].0).collect::<Vec<_>>().join(",")
    }

    /// Names it does not know are left out.
    pub fn read(text: &str) -> Vec<u8> {
        text.split(',').filter_map(|n| TOOLS.iter().position(|t| t.0 == n.trim())).map(|i| i as u8).collect()
    }

    /// Makes something usable of what someone wrote by hand.
    pub fn mend(&mut self) {
        let mut seen = Vec::new();
        let mut new = |t: &u8| !seen.contains(t) && { seen.push(*t); true };
        self.right.retain(&mut new);
        self.left.retain(&mut new);
        for tool in (0..TOOLS.len() as u8).filter(|t| Self::fixed(*t)) {
            if !self.has(tool) {
                self.right.push(tool);
            }
        }
        self.left.truncate(MOST.saturating_sub(self.right.len()));
        self.right.truncate(MOST);
    }
}

/// Tiles from the left, as many rows as it takes, each about `tile` wide. Also returns how high
/// all of that is.
pub fn grid(count: usize, body: Rect, y: f32, tile: f32, scale: f32) -> (Vec<Rect>, f32) {
    let px = |d: f32| (d * scale).round();
    let columns = ((body.w / px(tile)) as usize).max(1);
    let each = (body.w / columns as f32).min(px(tile + 8.0)).floor();
    let cells = (0..count).map(|i| {
        let (column, row) = ((i % columns) as f32, (i / columns) as f32);
        Rect::new(body.x + each * column, y + px(TILE_H) * row, each, px(TILE_H))
    });
    (cells.collect(), px(TILE_H) * count.div_ceil(columns).max(1) as f32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTarget {
    Done,
    Reset,
    Tool(u8),
    /// Shows the bar for these programs.
    Group(Group),
}

/// Everything below the header is where it is before scrolling.
#[derive(Clone, Debug)]
pub struct BarPage {
    pub scale: f32,
    pub title: Rect,
    pub hint: Rect,
    pub reset: Rect,
    pub done: Rect,
    pub body: Rect,
    pub scroll: Scroll,
    /// Whose bar this is.
    pub group: Group,
    pub groups: Vec<(Group, Rect)>,
    pub headings: Vec<(&'static str, Rect)>,
    pub cards: Vec<Rect>,
    /// Where a button can be dropped to be on the left or on the right.
    zones: [Rect; 2],
    pub left: Vec<(u8, Rect)>,
    pub right: Vec<(u8, Rect)>,
    pub others: Vec<(u8, Rect)>,
    /// The button being dragged, and where the finger is.
    pub lifted: Option<(u8, f32, f32)>,
}

impl BarPage {
    pub fn new(group: Group, bar: &Bar, w: f32, h: f32, scale: f32) -> Self {
        let px = |d: f32| (d * scale).round();
        let (side, head) = (px(12.0), px(56.0));
        let done = Rect::new(w - side - px(104.0), px(6.0), px(104.0), head - px(12.0));
        let reset = Rect { x: done.x - px(112.0), ..done };
        let title = Rect::new(side + px(6.0), px(6.0), px(120.0), head - px(12.0));
        let hint = Rect { x: title.right(), w: (reset.x - title.right()).max(0.0), ..title };
        let body = Rect::new(side, head, w - 2.0 * side, h - head - px(8.0));
        let (tile_h, gap, label) = (px(TILE_H), px(10.0), px(26.0));
        let mut p = Self {
            scale,
            title,
            hint,
            reset,
            done,
            body,
            scroll: Scroll::default(),
            group,
            groups: Vec::new(),
            headings: Vec::new(),
            cards: Vec::new(),
            zones: [body; 2],
            left: Vec::new(),
            right: Vec::new(),
            others: Vec::new(),
            lifted: None,
        };
        let fill = |tools: &[u8], to: &mut Vec<(u8, Rect)>, y: f32| {
            let (cells, high) = grid(tools.len(), body, y, 68.0, scale);
            to.extend(tools.iter().copied().zip(cells));
            high
        };
        let chip = px(118.0).min(body.w / Group::ALL.len() as f32);
        let chips = Group::ALL.iter().enumerate().map(|(i, g)| (*g, Rect::new(body.x + chip * i as f32, body.y, chip - px(8.0), px(48.0))));
        p.groups = chips.collect();
        let mut y = body.y + px(48.0);
        let n = (bar.left.len() + bar.right.len()) as f32;
        let each = (body.w / (n + 0.6)).min(px(64.0)).floor();
        if each >= px(50.0) {
            // As it looks on the keyboard.
            p.headings.push(("On the bar", Rect::new(body.x, y, body.w, label)));
            y += label;
            let card = Rect::new(body.x, y, body.w, tile_h);
            let right_x = card.right() - each * bar.right.len() as f32;
            p.left = bar.left.iter().enumerate().map(|(i, t)| (*t, Rect::new(card.x + each * i as f32, y, each, tile_h))).collect();
            p.right = bar.right.iter().enumerate().map(|(i, t)| (*t, Rect::new(right_x + each * i as f32, y, each, tile_h))).collect();
            let middle = ((card.x + each * bar.left.len() as f32 + right_x) / 2.0).round();
            p.zones = [Rect { w: middle - card.x, ..card }, Rect { x: middle, w: card.right() - middle, ..card }];
            p.cards.push(card);
            y += tile_h + gap;
        } else {
            for (i, (name, tools)) in [("On the left", &bar.left), ("On the right", &bar.right)].into_iter().enumerate() {
                p.headings.push((name, Rect::new(body.x, y, body.w, label)));
                y += label;
                let to = if i == 0 { &mut p.left } else { &mut p.right };
                let card = Rect::new(body.x, y, body.w, fill(tools, to, y));
                p.zones[i] = card;
                p.cards.push(card);
                y += card.h + gap;
            }
        }
        p.headings.push(("More buttons", Rect::new(body.x, y, body.w, label)));
        y += label;
        y += fill(&bar.others(), &mut p.others, y);
        p.scroll.limit(y - body.bottom());
        p
    }

    /// Lays it out again, keeping what the finger is doing.
    pub fn fit(&mut self, bar: &Bar, w: f32, h: f32, scale: f32) {
        let (at, lifted) = (self.scroll.clone(), self.lifted);
        *self = Self::new(self.group, bar, w, h, scale);
        let max = self.scroll.max;
        self.scroll = at;
        self.scroll.limit(max);
        self.lifted = lifted;
    }

    pub fn tiles(&self) -> impl Iterator<Item = &(u8, Rect)> {
        self.left.iter().chain(&self.right).chain(&self.others)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<BarTarget> {
        if self.done.contains(x, y) {
            return Some(BarTarget::Done);
        }
        if self.reset.contains(x, y) {
            return Some(BarTarget::Reset);
        }
        if !self.body.contains(x, y) {
            return None;
        }
        let y = y + self.scroll.at.round();
        let tile = self.tiles().find(|(_, r)| r.contains(x, y)).map(|(t, _)| BarTarget::Tool(*t));
        tile.or_else(|| self.groups.iter().find(|(_, r)| r.contains(x, y)).map(|(g, _)| BarTarget::Group(*g)))
    }

    /// Where on the bar a button goes when it is dropped here: whether on the right, and before
    /// which of the others.
    pub fn place(&self, tool: u8, x: f32, y: f32) -> Option<(bool, usize)> {
        let y = y + self.scroll.at.round();
        let slack = 14.0 * self.scale;
        let near = |z: &Rect| y > z.y - slack && y < z.bottom() + slack && x > z.x - slack && x < z.right() + slack;
        let right = !near(&self.zones[0]) || (self.zones[1].y == self.zones[0].y && x >= self.zones[1].x);
        if right && !near(&self.zones[1]) {
            return None;
        }
        let side = if right { &self.right } else { &self.left };
        let before = |r: &Rect| r.bottom() <= y || (r.y <= y && r.center().0 < x);
        Some((right, side.iter().filter(|(t, r)| *t != tool && before(r)).count()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> u8 {
        TOOLS.iter().position(|t| t.0 == name).unwrap() as u8
    }

    #[test]
    fn it_begins_as_it_always_was() {
        let bar = Bar::default();
        assert_eq!(Bar::write(&bar.left), "select,copy,paste,clipboard,screenshot,cut,select_all,undo,redo,stop,emoji,switch_app");
        assert_eq!(Bar::write(&bar.right), "navigate,full,split,mini,trackpad,settings,hide");
        assert!(TOOLS.len() > 30 && TOOLS.len() < 200);
        for (i, (name, key)) in TOOLS.iter().enumerate() {
            assert!(!key.name.is_empty() && TOOLS.iter().position(|t| t.0 == *name) == Some(i), "{name}");
        }
    }

    #[test]
    fn it_survives_its_file_and_bad_hands() {
        let mut bar = Bar::default();
        assert!(bar.put(tool("save"), false, 2) && bar.put(tool("copy"), true, 0));
        bar.take(tool("mini"));
        let again = Bar { left: Bar::read(&Bar::write(&bar.left)), right: Bar::read(&Bar::write(&bar.right)) };
        assert_eq!(again, bar);
        let mut bad = Bar { left: Bar::read("copy, copy ,nonsense,,hide,paste"), right: Bar::read("copy") };
        bad.mend();
        assert_eq!((Bar::write(&bad.left), Bar::write(&bad.right)), ("hide,paste".into(), "copy,settings".into()));
        let mut empty = Bar { left: vec![], right: vec![] };
        empty.mend();
        assert_eq!(Bar::write(&empty.right), "settings,hide");
    }

    #[test]
    fn there_is_an_end_to_it() {
        let mut bar = Bar::default();
        for t in bar.others() {
            bar.put(t, false, 99);
        }
        assert_eq!(bar.left.len() + bar.right.len(), MOST);
        assert!(!bar.put(bar.others()[0], true, 0));
        assert!(bar.put(tool("copy"), true, 0), "moving always works");
    }

    #[test]
    fn everything_can_be_touched_and_dropped_anywhere() {
        let mut long = Bar::default();
        for t in long.others() {
            long.put(t, false, 99);
        }
        for bar in [Bar::default(), long, Bar { left: vec![], right: Bar::read("settings,hide") }] {
            for (w, h) in [(1600.0, 510.0), (2560.0, 508.0), (850.0, 650.0), (1600.0, 380.0)] {
                let mut p = BarPage::new(Group::Other, &bar, w, h, 1.25);
                for (g, r) in p.groups.clone() {
                    assert!(r.w / 10.8 >= 10.0 && r.h / 10.8 >= 5.0);
                    assert_eq!(p.hit(r.center().0, r.center().1), Some(BarTarget::Group(g)));
                }
                assert_eq!(p.tiles().count(), TOOLS.len());
                let tiles: Vec<_> = p.tiles().copied().collect();
                for (t, r) in tiles {
                    assert!(r.w / 10.8 >= 5.7 && r.h / 10.8 >= 6.0, "{r:?} at {w}x{h}");
                    p.scroll.at = (r.bottom() - p.body.bottom()).clamp(0.0, p.scroll.max).ceil();
                    let (x, y) = r.center();
                    assert_eq!(p.hit(x, y - p.scroll.at), Some(BarTarget::Tool(t)), "at {w}x{h}");
                }
                p.scroll.at = 0.0;
                // Dropped on the left edge of a tile, a new button takes its place.
                for (right, side) in [(false, &p.left), (true, &p.right)] {
                    for (i, (_, r)) in side.iter().enumerate() {
                        assert_eq!(p.place(200, r.x + 3.0, r.center().1), Some((right, i)), "at {w}x{h}");
                    }
                }
                let below = p.others[0].1;
                assert_eq!(p.place(0, below.center().0, below.bottom() + 40.0), None);
            }
        }
    }
}
