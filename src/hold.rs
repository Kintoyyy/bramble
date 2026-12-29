//! Holding a key: its other characters pop up above it, and the finger slides to one of them.

use crate::layout::{Key, Rect};

/// Relatives of a character that are on no key.
const RELATIVES: &[(char, &str)] = &[
    ('a', "àáâäæãå"),
    ('c', "ç"),
    ('e', "éèêë"),
    ('i', "íìîï"),
    ('n', "ñ"),
    ('o', "óòôöõøœ"),
    ('s', "ß"),
    ('u', "úùûü"),
    ('y', "ýÿ"),
    ('0', "°"),
    ('4', "₱€£¥"),
    ('-', "–—"),
    ('=', "≠±"),
    ('.', "…•"),
    ('/', "÷"),
];
const CELL_W: f32 = 50.0;
const CELL_H: f32 = 56.0;

/// What a key can type besides what it has just typed, the most likely one first.
/// `shift` is whether it typed its upper legend, `upper` whether letters are capitals.
pub fn others(key: &Key, shift: bool, upper: bool) -> Vec<char> {
    let Some(own) = key.char() else { return Vec::new() };
    let one = |label: &str| label.chars().next().filter(|c| label.len() == 1 && c.is_ascii_graphic());
    let mut all = Vec::new();
    if !own.is_ascii_lowercase() {
        all.extend(if shift { Some(own) } else { one(key.shift) });
    }
    all.extend(one(key.fn_label));
    let relatives = RELATIVES.iter().find(|(c, _)| *c == own).map_or("", |(_, r)| r);
    for c in relatives.chars() {
        // ß has no capital that anyone would expect here.
        let large = c.to_uppercase().next().filter(|_| upper && c.to_uppercase().count() == 1);
        all.push(large.unwrap_or(c));
    }
    all
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub cells: Vec<(char, Rect)>,
    pub chosen: Option<usize>,
    /// The key it belongs to.
    key: Rect,
}

impl Popup {
    /// The first one is right above the key; the others go where there is room.
    pub fn new(chars: &[char], key: Rect, width: f32, scale: f32) -> Self {
        let edge = (4.0 * scale).round();
        let n = chars.len() as f32;
        let w = (CELL_W * scale).max(key.w).min((width - 2.0 * edge) / n).round();
        let h = (CELL_H * scale).round();
        let first = (key.center().0 - w / 2.0).clamp(edge, width - edge - w).round();
        let y = (key.y - h - edge).max(edge);
        let right = first + w * n <= width - edge;
        // Neither side may have room for all of them.
        let start = if right { first } else { first.max(edge + w * (n - 1.0)) };
        let step = if right { w } else { -w };
        let cells = chars.iter().enumerate().map(|(i, c)| (*c, Rect::new(start + step * i as f32, y, w, h))).collect();
        Self { cells, chosen: Some(0), key }
    }

    /// All cells together.
    pub fn bounds(&self) -> Rect {
        let left = self.cells.iter().map(|(_, r)| r.x).fold(f32::MAX, f32::min);
        let right = self.cells.iter().map(|(_, r)| r.right()).fold(0.0, f32::max);
        Rect { x: left, w: right - left, ..self.cells[0].1 }
    }

    /// The finger chooses by going sideways, on the key or above it. Below the key it takes
    /// everything back. Returns whether something changed.
    pub fn slide(&mut self, x: f32, y: f32) -> bool {
        let before = self.chosen;
        let off = |r: &Rect| (r.center().0 - x).abs();
        self.chosen = if y > self.key.bottom() + self.key.h * 0.5 {
            None
        } else {
            (0..self.cells.len()).min_by(|a, b| off(&self.cells[*a].1).total_cmp(&off(&self.cells[*b].1)))
        };
        before != self.chosen
    }

    pub fn choice(&self) -> Option<char> {
        self.chosen.map(|i| self.cells[i].0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Layout, Mode, Zone, window_size};
    use crate::settings::Settings;

    fn layout(mode: Mode) -> Layout {
        let s = Settings { mode, ..Settings::default() };
        let (w, h) = window_size(&s, 1600, 2560, 1.25);
        Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25)
    }

    #[test]
    fn it_offers_what_the_key_shows() {
        let of = |mode, label: &str, shift, upper| {
            let l = layout(mode);
            let k = l.keys.iter().find(|k| k.zone == Zone::Keys && k.key.label == label).unwrap();
            others(&k.key, shift, upper).into_iter().collect::<String>()
        };
        assert_eq!(of(Mode::Full, "1", false, false), "!");
        assert_eq!(of(Mode::Full, "1", true, false), "1", "with Shift it is the other way round");
        assert_eq!(of(Mode::Full, "4", false, false), "$₱€£¥");
        assert_eq!(of(Mode::Full, "e", false, false), "éèêë");
        assert_eq!(of(Mode::Full, "e", true, true), "ÉÈÊË");
        assert_eq!(of(Mode::Full, "k", false, false), "", "k goes on repeating");
        assert_eq!(of(Mode::Mini, "k", false, false), ";");
        assert_eq!(of(Mode::Mini, "o", false, false), "]óòôöõøœ");
        assert_eq!(of(Mode::Split, "[", false, false), "{]");
        assert_eq!(of(Mode::Full, "s", true, true), "ß");
        assert_eq!(of(Mode::Split, "Esc", false, false), "");
    }

    #[test]
    fn every_character_can_be_reached() {
        for mode in [Mode::Full, Mode::Split, Mode::Mini] {
            let l = layout(mode);
            for k in l.keys.iter().filter(|k| k.zone == Zone::Keys) {
                let chars = others(&k.key, false, false);
                if chars.is_empty() {
                    continue;
                }
                let mut p = Popup::new(&chars, k.face, l.width, 1.25);
                assert_eq!(p.choice(), Some(chars[0]));
                let all = p.bounds();
                assert!(all.x >= 0.0 && all.right() <= l.width && all.y >= 0.0, "{mode:?} {} {all:?}", k.key.label);
                assert!(all.w / chars.len() as f32 / 10.8 >= 5.4);
                assert!(all.bottom() <= k.face.bottom());
                let y = k.face.center().1;
                for (c, r) in p.cells.clone() {
                    p.slide(r.center().0, y);
                    assert_eq!(p.choice(), Some(c), "{mode:?} {}", k.key.label);
                }
                p.slide(k.face.center().0, k.face.bottom() + k.face.h);
                assert_eq!(p.choice(), None, "going down takes it back");
            }
        }
    }
}
