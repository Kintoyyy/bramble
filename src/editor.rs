//! The page where a theme is edited: a sample that changes as you go, the parts that have a
//! colour, and sliders for the part that is chosen.

use crate::layout::Rect;
use crate::theme::{Ink, Recipe, Style, from_hsv, to_hsv};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Background,
    Key,
    Special,
    Letter,
    Legend,
    Accent,
}

impl Part {
    pub const ALL: [Part; 6] = [Part::Background, Part::Key, Part::Special, Part::Letter, Part::Legend, Part::Accent];

    pub fn title(self) -> &'static str {
        match self {
            Part::Background => "Background",
            Part::Key => "Letter keys",
            Part::Special => "Other keys",
            Part::Letter => "Letters",
            Part::Legend => "Small labels",
            Part::Accent => "Accent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Hue,
    Saturation,
    Brightness,
    Solidity,
    Edge,
    Shadow,
}

impl Knob {
    pub const ALL: [Knob; 6] = [Knob::Hue, Knob::Saturation, Knob::Brightness, Knob::Solidity, Knob::Edge, Knob::Shadow];

    pub fn title(self) -> &'static str {
        match self {
            Knob::Hue => "Color",
            Knob::Saturation => "Strength",
            Knob::Brightness => "Brightness",
            Knob::Solidity => "Solid",
            Knob::Edge => "Key edges",
            Knob::Shadow => "Key shadow",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditTarget {
    Save,
    Cancel,
    Delete,
    Part(Part),
    Style(Style),
    Knob(Knob),
}

impl EditTarget {
    pub fn title(self) -> &'static str {
        match self {
            EditTarget::Save => "Save",
            EditTarget::Cancel => "Cancel",
            EditTarget::Delete => "Delete",
            EditTarget::Part(p) => p.title(),
            EditTarget::Style(s) => s.name(),
            EditTarget::Knob(k) => k.title(),
        }
    }
}

pub struct Editor {
    pub name: String,
    pub recipe: Recipe,
    /// It is saved already, so it can be deleted.
    pub saved: bool,
    pub part: Part,
    /// Colour of the part. Kept apart from the recipe because grey has no hue to go back to.
    pub hsv: (f32, f32, f32),
    pub scale: f32,
    pub sample: Rect,
    pub title: Rect,
    pub buttons: Vec<(EditTarget, Rect)>,
    pub parts: Vec<(Part, Rect)>,
    pub styles: Vec<(Style, Rect)>,
    /// Knob, its whole row, and its track.
    pub knobs: Vec<(Knob, Rect, Rect)>,
}

impl Editor {
    pub fn new(name: String, recipe: Recipe, saved: bool, w: f32, h: f32, scale: f32) -> Self {
        let mut e = Self {
            name,
            recipe,
            saved,
            part: Part::Background,
            hsv: (0.0, 0.0, 0.0),
            scale,
            sample: Rect::default(),
            title: Rect::default(),
            buttons: Vec::new(),
            parts: Vec::new(),
            styles: Vec::new(),
            knobs: Vec::new(),
        };
        e.choose(Part::Background);
        e.fit(w, h, scale);
        e
    }

    pub fn fit(&mut self, w: f32, h: f32, scale: f32) {
        self.scale = scale;
        let px = |d: f32| (d * scale).round();
        let (side, gap, head) = (px(12.0), px(8.0), px(56.0));
        self.buttons.clear();
        let mut x = w - side;
        for t in [EditTarget::Save, EditTarget::Cancel, EditTarget::Delete] {
            if t == EditTarget::Delete && !self.saved {
                continue;
            }
            x -= px(88.0);
            self.buttons.push((t, Rect::new(x, px(6.0), px(88.0), head - px(12.0))));
            x -= px(6.0);
        }
        self.title = Rect::new(side + px(6.0), px(6.0), x - side - px(6.0), head - px(12.0));

        let body = Rect::new(side, head, w - 2.0 * side, h - head - px(8.0));
        let (sample, middle, right);
        if w / scale > 1000.0 {
            // Sample, parts and sliders side by side.
            let unit = body.w / 100.0;
            sample = Rect { w: (unit * 34.0).round(), ..body };
            middle = Rect { x: sample.right() + gap, w: (unit * 25.0).round(), ..body };
            right = Rect { x: middle.right() + gap, w: body.right() - middle.right() - gap, ..body };
        } else {
            let top = (body.h * 0.44).round();
            sample = Rect { w: (body.w * 0.46).round(), h: top, ..body };
            middle = Rect::new(sample.right() + gap, body.y, body.right() - sample.right() - gap, top);
            right = Rect { y: body.y + top + gap, h: body.h - top - gap, ..body };
        }
        self.sample = sample;
        // Two columns of parts, and the styles below them.
        let row = ((middle.h + gap) / 5.0).floor();
        let cell = |i: usize| {
            let r = Rect { y: middle.y + row * (i / 2) as f32, h: row - gap, ..middle }.slice(i % 2, 2);
            Rect { x: r.x + if i % 2 == 1 { gap / 2.0 } else { 0.0 }, w: r.w - gap / 2.0, ..r }
        };
        self.parts = Part::ALL.into_iter().enumerate().map(|(i, p)| (p, cell(i))).collect();
        self.styles = Style::ALL.into_iter().enumerate().map(|(i, s)| (s, cell(i + 6))).collect();
        let row = (right.h / Knob::ALL.len() as f32).floor();
        let label = px(92.0);
        self.knobs = Knob::ALL
            .into_iter()
            .enumerate()
            .map(|(i, k)| {
                let r = Rect { y: right.y + row * i as f32, h: row, ..right };
                (k, r, Rect::new(r.x + label + px(14.0), r.y, r.w - label - px(28.0 + 48.0), r.h))
            })
            .collect();
    }

    fn ink(&self) -> Ink {
        let r = &self.recipe;
        match self.part {
            Part::Background => r.background,
            Part::Key => r.key,
            Part::Special => r.special,
            Part::Letter => (r.letter, 1.0),
            Part::Legend => (r.legend, 1.0),
            Part::Accent => (r.accent, 1.0),
        }
    }

    fn set_ink(&mut self, ink: Ink) {
        let r = &mut self.recipe;
        match self.part {
            Part::Background => r.background = ink,
            Part::Key => r.key = ink,
            Part::Special => r.special = ink,
            Part::Letter => r.letter = ink.0,
            Part::Legend => r.legend = ink.0,
            Part::Accent => r.accent = ink.0,
        }
    }

    pub fn choose(&mut self, part: Part) {
        self.part = part;
        self.hsv = to_hsv(self.ink().0);
    }

    /// Whether the slider does anything for this part and style.
    pub fn applies(&self, k: Knob) -> bool {
        match k {
            Knob::Solidity => match self.part {
                Part::Background => self.recipe.style.glassy(),
                Part::Key | Part::Special => self.recipe.style != Style::Sculpted,
                _ => false,
            },
            Knob::Edge | Knob::Shadow => self.recipe.style != Style::Sculpted,
            _ => true,
        }
    }

    /// 0 to 1.
    pub fn value(&self, k: Knob) -> f32 {
        match k {
            Knob::Hue => self.hsv.0 / 360.0,
            Knob::Saturation => self.hsv.1,
            Knob::Brightness => self.hsv.2,
            Knob::Solidity => self.ink().1,
            Knob::Edge => self.recipe.edge,
            Knob::Shadow => self.recipe.shadow,
        }
    }

    pub fn turn(&mut self, k: Knob, to: f32) {
        let to = (to.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if !self.applies(k) {
            return;
        }
        match k {
            Knob::Hue => {
                self.hsv.0 = to * 359.0;
                // Grey and black have no hue to see; give them a little.
                self.hsv.1 = self.hsv.1.max(0.08);
                self.hsv.2 = self.hsv.2.max(0.08);
            }
            Knob::Saturation => self.hsv.1 = to,
            Knob::Brightness => self.hsv.2 = to,
            // Something has to be left to see of the keys, but there may be nothing behind them.
            Knob::Solidity => {
                let least = if self.part == Part::Background { 0.0 } else { 0.05 };
                return self.set_ink((self.ink().0, to.max(least)));
            }
            Knob::Edge => self.recipe.edge = to,
            Knob::Shadow => self.recipe.shadow = to,
        }
        if matches!(k, Knob::Hue | Knob::Saturation | Knob::Brightness) {
            let (h, s, v) = self.hsv;
            self.set_ink((from_hsv(h, s, v), self.ink().1));
        }
    }

    /// The colours to show along a slider's track.
    pub fn track(&self, k: Knob) -> Vec<u32> {
        let (h, s, v) = self.hsv;
        match k {
            Knob::Hue => (0..=6).map(|i| from_hsv(i as f32 * 60.0, 0.75, 0.95)).collect(),
            Knob::Saturation => vec![from_hsv(h, 0.0, v.max(0.3)), from_hsv(h, 1.0, v.max(0.3))],
            Knob::Brightness => vec![0, from_hsv(h, s, 1.0)],
            _ => Vec::new(),
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<EditTarget> {
        if let Some((t, _)) = self.buttons.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(*t);
        }
        if let Some((p, _)) = self.parts.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(EditTarget::Part(*p));
        }
        if let Some((s, _)) = self.styles.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(EditTarget::Style(*s));
        }
        let (k, ..) = self.knobs.iter().find(|(_, r, _)| r.contains(x, y))?;
        self.applies(*k).then_some(EditTarget::Knob(*k))
    }

    /// A finger at `x` on this slider.
    pub fn slide(&mut self, k: Knob, x: f32) {
        if let Some((_, _, track)) = self.knobs.iter().find(|(n, ..)| *n == k) {
            self.turn(k, (x - track.x) / track.w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ACCENTS, Theme, ThemeId};

    fn editor(id: ThemeId, w: f32, h: f32) -> Editor {
        Editor::new("My theme".into(), Theme::new(id, ACCENTS[0]).recipe(), true, w, h, 1.25)
    }

    #[test]
    fn everything_can_be_touched_and_nothing_overlaps() {
        for (w, h) in [(1600.0, 510.0), (1600.0, 380.0), (2560.0, 508.0), (850.0, 650.0)] {
            let e = editor(ThemeId::Glass, w, h);
            let mut all: Vec<(EditTarget, Rect)> = e.buttons.clone();
            all.extend(e.parts.iter().map(|(p, r)| (EditTarget::Part(*p), *r)));
            all.extend(e.styles.iter().map(|(s, r)| (EditTarget::Style(*s), *r)));
            all.extend(e.knobs.iter().map(|(k, _, track)| (EditTarget::Knob(*k), *track)));
            for (t, r) in all {
                assert_eq!(e.hit(r.center().0, r.center().1), Some(t), "{t:?} at {w}x{h}");
                assert!(r.h / 10.8 > 3.5 && r.w / 10.8 > 7.0, "{t:?} is {r:?} at {w}x{h}");
                assert!(r.right() <= w && r.bottom() <= h && r.x >= e.sample.x);
            }
            assert!(e.sample.w > 300.0 && e.sample.h > 150.0);
        }
    }

    #[test]
    fn sliders_change_only_the_chosen_part() {
        let mut e = editor(ThemeId::Modern, 1600.0, 510.0);
        let before = e.recipe;
        e.choose(Part::Key);
        e.turn(Knob::Hue, 0.5);
        e.turn(Knob::Saturation, 1.0);
        e.turn(Knob::Brightness, 1.0);
        let (h, s, v) = to_hsv(e.recipe.key.0);
        assert!((h - 180.0).abs() < 2.0 && s == 1.0 && v == 1.0);
        assert_eq!(Recipe { key: before.key, ..e.recipe }, before);
        // Through black and back without losing the colour.
        e.turn(Knob::Brightness, 0.0);
        e.turn(Knob::Brightness, 1.0);
        assert_eq!(to_hsv(e.recipe.key.0).0.round(), h.round());
    }

    #[test]
    fn only_the_background_can_be_nothing_at_all() {
        let mut e = editor(ThemeId::Modern, 1600.0, 510.0);
        assert!(!e.applies(Knob::Solidity));
        e.recipe.style = Style::Frosted;
        assert!(e.applies(Knob::Solidity));
        e.turn(Knob::Solidity, 0.0);
        assert_eq!(e.recipe.background.1, 0.0);
        e.choose(Part::Key);
        e.turn(Knob::Solidity, 0.0);
        assert!(e.recipe.key.1 > 0.0);
    }
}
