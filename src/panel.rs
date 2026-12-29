//! Geometry of the settings screen, which takes the place of the keys while it is open.
//! What it shows comes straight from `settings::SPECS`.

use crate::layout::Rect;
use crate::settings::{Item, SPECS, Tab};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Forget,
    Reset,
}

impl Button {
    pub fn title(self) -> &'static str {
        match self {
            Button::Forget => "Forget what I typed",
            Button::Reset => "Reset all settings",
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
    Button(Button),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub item: Item,
    pub card: Rect,
    pub title: Rect,
    /// One per option; empty for on/off settings.
    pub choices: Vec<Rect>,
    pub switch: Option<Rect>,
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub tab: Tab,
    pub scale: f32,
    pub tabs: Vec<(Tab, Rect)>,
    pub close: Rect,
    pub rows: Vec<Row>,
    pub buttons: Vec<(Button, Rect)>,
}

/// The floating keyboard grows to at least this while its settings are open.
pub const MIN_SIZE: (f32, f32) = (640.0, 520.0);

impl Panel {
    pub fn new(tab: Tab, w: f32, h: f32, scale: f32) -> Self {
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

        let items: Vec<Item> = SPECS.iter().filter(|s| s.tab == tab).map(|s| s.item).collect();
        let actions: &[Button] = if tab == Tab::General { &[Button::Forget, Button::Reset] } else { &[] };
        let columns = if w / scale > 1000.0 { 2 } else { 1 };
        let gap = px(8.0);
        let per_column = (items.len() + actions.len()).div_ceil(columns);
        let body = Rect::new(side, head, w - 2.0 * side, h - head - side + gap);
        let row_h = (body.h / per_column as f32).floor().min(px(72.0));
        let column_w = ((body.w - gap * (columns - 1) as f32) / columns as f32).floor();
        let card = |i: usize| {
            let (column, row) = (i / per_column, i % per_column);
            Rect::new(body.x + (column_w + gap) * column as f32, body.y + row_h * row as f32, column_w, row_h - gap)
        };
        let rows = items.iter().enumerate().map(|(i, item)| Self::row(*item, card(i), scale)).collect();
        let buttons = actions.iter().enumerate().map(|(i, b)| (*b, card(items.len() + i))).collect();
        Self { tab, scale, tabs, close, rows, buttons }
    }

    fn row(item: Item, card: Rect, scale: f32) -> Row {
        let px = |d: f32| (d * scale).round();
        let options = item.spec().options;
        let pad = px(14.0);
        let on_off = options == ["Off", "On"];
        let mut row = Row { item, card, title: card, choices: Vec::new(), switch: None };
        let right = card.right() - pad;
        let left = if on_off {
            let (w, h) = (px(50.0), px(28.0));
            row.switch = Some(Rect::new(right - w, (card.center().1 - h / 2.0).round(), w, h));
            right - w
        } else {
            let each = px(match item {
                Item::Accent => 48.0,
                Item::PointerSpeed => 46.0,
                _ => 92.0,
            });
            let room = card.w * 0.66;
            let w = (each * options.len() as f32).min(room).round();
            let area = Rect { x: right - w, y: card.y + px(4.0), w, h: card.h - px(8.0) };
            row.choices = (0..options.len()).map(|i| area.slice(i, options.len())).collect();
            area.x
        };
        row.title = Rect { x: card.x + pad, w: left - card.x - 2.0 * pad, ..card };
        row
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<PanelTarget> {
        if self.close.contains(x, y) {
            return Some(PanelTarget::Close);
        }
        if let Some((t, _)) = self.tabs.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(PanelTarget::Tab(*t));
        }
        if let Some((b, _)) = self.buttons.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(PanelTarget::Button(*b));
        }
        let row = self.rows.iter().find(|r| r.card.contains(x, y))?;
        if row.switch.is_some() {
            return Some(PanelTarget::Flip(row.item));
        }
        let i = row.choices.iter().position(|r| r.contains(x, y))?;
        Some(PanelTarget::Choose(row.item, i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_can_be_touched_at_every_size() {
        for (w, h) in [(1600.0, 510.0), (2560.0, 508.0), (800.0, 650.0)] {
            let mut seen = 0;
            for tab in Tab::ALL {
                let p = Panel::new(tab, w, h, 1.25);
                assert!(p.tabs.last().unwrap().1.right() < p.close.x);
                for r in &p.rows {
                    seen += 1;
                    assert!(r.card.bottom() <= h, "{:?} runs off a {w}x{h} window", r.item);
                    assert!(r.title.w >= 120.0 * 1.25, "{:?} has no room for its name at {w}", r.item);
                    assert!(r.card.h >= 38.0 * 1.25, "{:?} is only {} high at {w}x{h}", r.item, r.card.h);
                    if let Some(s) = r.switch {
                        assert_eq!(p.hit(s.center().0, s.center().1), Some(PanelTarget::Flip(r.item)));
                    }
                    for (i, c) in r.choices.iter().enumerate() {
                        assert!(c.w / 10.8 >= 4.9, "{:?} option is {:.1} mm wide", r.item, c.w / 10.8);
                        assert_eq!(p.hit(c.center().0, c.center().1), Some(PanelTarget::Choose(r.item, i)));
                    }
                }
                for (b, r) in &p.buttons {
                    assert_eq!(p.hit(r.center().0, r.center().1), Some(PanelTarget::Button(*b)));
                }
            }
            assert_eq!(seen, SPECS.len(), "every setting is on some tab");
        }
    }
}
