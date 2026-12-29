//! What was copied lately, and the page that shows it in place of the keys.
//!
//! Clips live in memory only. Pinned ones are also kept as files, so they survive a restart.

use crate::layout::Rect;
use crate::scroll::Scroll;
use std::path::PathBuf;
use std::sync::Arc;

/// Pixels, premultiplied BGRA.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Picture {
    /// The whole picture as a PNG file.
    pub png: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    /// A small copy to show.
    pub small: Arc<Pixels>,
}

#[derive(Clone, Debug)]
pub enum Body {
    Text(Arc<str>),
    Picture(Picture),
}

impl Body {
    pub fn is_picture(&self) -> bool {
        matches!(self, Body::Picture(_))
    }

    fn bytes(&self) -> usize {
        match self {
            Body::Text(t) => t.len(),
            Body::Picture(p) => p.png.len() + p.small.data.len(),
        }
    }

    fn same(&self, other: &Body) -> bool {
        match (self, other) {
            (Body::Text(a), Body::Text(b)) => a == b,
            (Body::Picture(a), Body::Picture(b)) => a.png == b.png,
            _ => false,
        }
    }

    /// One line about its size.
    fn note(&self) -> String {
        match self {
            Body::Picture(p) => format!("{} × {}", p.width, p.height),
            Body::Text(t) => {
                let lines = t.lines().count();
                let size = match t.len() {
                    0..10_000 => String::new(),
                    n @ 10_000..1_000_000 => format!(", {} KB", n / 1000),
                    n => format!(", {:.1} MB", n as f32 / 1e6),
                };
                match lines {
                    0 | 1 => format!("{} characters{size}", grouped(t.chars().count())),
                    _ => format!("{} lines{size}", grouped(lines)),
                }
            }
        }
    }
}

/// 12,345
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The start of a text, enough for a card.
fn preview(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .skip_while(|l| l.trim().is_empty())
        .take(8)
        .map(|l| l.trim_end().chars().take(240).collect::<String>().replace('\t', "    "))
        .collect();
    // Code from deep inside a file would otherwise show as empty space.
    let indent = lines.iter().filter(|l| !l.is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    lines.iter().map(|l| l.get(indent..).unwrap_or("")).collect::<Vec<_>>().join("\n")
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub id: u64,
    pub body: Body,
    pub preview: String,
    pub note: String,
    /// Where it is kept, for pinned clips.
    pub file: Option<PathBuf>,
}

impl Clip {
    pub fn pinned(&self) -> bool {
        self.file.is_some()
    }
}

/// Older clips make way when together they are larger than this.
const BUDGET: usize = 128 << 20;

#[derive(Default)]
pub struct Clips {
    /// The latest first.
    pub list: Vec<Clip>,
    ids: u64,
}

impl Clips {
    fn insert(&mut self, at: usize, body: Body, file: Option<PathBuf>) {
        self.ids += 1;
        let text = if let Body::Text(t) = &body { preview(t) } else { String::new() };
        let note = body.note();
        self.list.insert(at, Clip { id: self.ids, body, preview: text, note, file });
    }

    /// Something was copied.
    pub fn add(&mut self, body: Body, keep: usize) {
        match self.list.iter().position(|c| c.body.same(&body)) {
            Some(i) => {
                let clip = self.list.remove(i);
                self.list.insert(0, clip);
            }
            None => self.insert(0, body, None),
        }
        self.trim(keep);
    }

    /// Pinned clips from the last time, the latest first.
    pub fn restore(&mut self, kept: Vec<(PathBuf, Body)>) {
        for (file, body) in kept {
            match self.list.iter_mut().find(|c| c.body.same(&body)) {
                Some(c) => c.file = Some(file),
                None => self.insert(self.list.len(), body, Some(file)),
            }
        }
    }

    pub fn trim(&mut self, keep: usize) {
        let too_much = |list: &[Clip]| {
            let loose = list.iter().filter(|c| !c.pinned()).count();
            loose > keep || list.iter().map(|c| c.body.bytes()).sum::<usize>() > BUDGET
        };
        // The one that was just copied always stays.
        while too_much(&self.list)
            && let Some(i) = self.list.iter().rposition(|c| !c.pinned()).filter(|i| *i > 0)
        {
            self.list.remove(i);
        }
    }

    pub fn find(&self, id: u64) -> Option<&Clip> {
        self.list.iter().find(|c| c.id == id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Clip> {
        self.list.iter_mut().find(|c| c.id == id)
    }

    pub fn remove(&mut self, id: u64) -> Option<Clip> {
        let i = self.list.iter().position(|c| c.id == id)?;
        Some(self.list.remove(i))
    }

    /// Forgets everything that is not pinned.
    pub fn clear(&mut self) {
        self.list.retain(Clip::pinned);
    }
}

// ---- the page ------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Text,
    Pictures,
    Pinned,
}

impl Filter {
    const ALL: [Filter; 4] = [Filter::All, Filter::Text, Filter::Pictures, Filter::Pinned];

    pub fn title(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Text => "Text",
            Filter::Pictures => "Pictures",
            Filter::Pinned => "Pinned",
        }
    }

    fn shows(self, c: &Clip) -> bool {
        match self {
            Filter::All => true,
            Filter::Text => !c.body.is_picture(),
            Filter::Pictures => c.body.is_picture(),
            Filter::Pinned => c.pinned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipTarget {
    Close,
    Filter(Filter),
    Clear,
    Paste(u64),
    Pin(u64),
    /// Shows all of it.
    Open(u64),
    Back,
    /// Types it key by key, for places that cannot paste.
    TypeOut(u64),
    Delete(u64),
}

#[derive(Clone, Debug)]
pub struct Card {
    pub id: u64,
    /// Before scrolling.
    pub at: Rect,
}

impl Card {
    /// The part that shows the clip; the rest are its two buttons.
    pub fn content(at: Rect, s: f32) -> Rect {
        Rect { w: at.w - 48.0 * s, ..at }
    }
    pub fn pin(at: Rect, s: f32) -> Rect {
        Rect::new(at.right() - 48.0 * s, at.y, 48.0 * s, at.h / 2.0)
    }
    pub fn open(at: Rect, s: f32) -> Rect {
        Rect::new(at.right() - 48.0 * s, at.y + at.h / 2.0, 48.0 * s, at.h / 2.0)
    }
}

pub struct ClipPage {
    pub scale: f32,
    /// Too narrow for words: the buttons at the top are icons.
    pub compact: bool,
    /// There is little room, so header and cards are lower.
    tight: bool,
    pub filter: Filter,
    /// The clip that is shown in full.
    pub open: Option<u64>,
    pub scroll: Scroll,
    pub header: Vec<(ClipTarget, Rect)>,
    pub body: Rect,
    pub cards: Vec<Card>,
    /// The open text as lines that fit: start and end in bytes.
    pub rows: Vec<(usize, usize)>,
    /// "Clear" was tapped once.
    pub sure: bool,
}

pub const HEADER_H: f32 = 56.0;
const CARD_H: f32 = 112.0;
/// Between the halves of the split keyboard there is less room.
pub const COMPACT_W: f32 = 560.0;
/// Lower than this, everything is a little less high.
pub const LOW_H: f32 = 270.0;
const COMPACT_HEADER_H: f32 = 50.0;
const COMPACT_CARD_H: f32 = 92.0;
/// Narrower than this it cannot be used.
pub const LEAST_W: f32 = 300.0;
/// Of the text of an open clip.
pub const TEXT_SIZE: f32 = 14.0;
pub const ROW_H: f32 = 19.0;
/// Width of a letter of Cascadia Mono relative to its size.
const MONO: f32 = 0.586;

impl ClipPage {
    pub fn new(clips: &Clips, area: Rect, scale: f32) -> Self {
        let mut p = Self {
            scale,
            compact: false,
            tight: false,
            filter: Filter::All,
            open: None,
            scroll: Scroll::default(),
            header: Vec::new(),
            body: Rect::default(),
            cards: Vec::new(),
            rows: Vec::new(),
            sure: false,
        };
        p.fit(clips, area, scale);
        p
    }

    /// Lays everything out for this part of the window and these clips.
    pub fn fit(&mut self, clips: &Clips, area: Rect, scale: f32) {
        self.scale = scale;
        self.compact = area.w < COMPACT_W * scale;
        let px = |d: f32| (d * scale).round();
        let side = px(if self.compact { 6.0 } else { 12.0 });
        self.tight = self.compact || area.h < LOW_H * scale;
        let head = px(if self.tight { COMPACT_HEADER_H } else { HEADER_H });
        self.body = Rect::new(area.x + side, area.y + head, area.w - 2.0 * side, area.h - head - px(8.0));
        self.open = self.open.filter(|id| clips.find(*id).is_some());
        self.arrange_header(clips, area);
        match self.open.and_then(|id| clips.find(id)) {
            Some(Clip { body: Body::Text(text), .. }) => {
                let columns = ((self.body.w - px(28.0)) / (TEXT_SIZE * scale).round() / MONO) as usize;
                self.rows = wrapped(text, columns.max(20));
                self.scroll.limit(self.rows.len() as f32 * px(ROW_H) + px(20.0) - self.body.h);
            }
            Some(_) => self.scroll.limit(0.0),
            None => self.arrange_cards(clips),
        }
    }

    fn arrange_header(&mut self, clips: &Clips, area: Rect) {
        let px = |d: f32| (d * self.scale).round();
        let (y, h) = if self.tight { (area.y + px(2.0), px(COMPACT_HEADER_H - 4.0)) } else { (area.y + px(6.0), px(HEADER_H - 12.0)) };
        let (side, gap) = if self.compact { (px(4.0), 0.0) } else { (px(12.0), px(6.0)) };
        // Six of them at most.
        let small = ((area.w - 2.0 * side) / 6.0).floor().min(px(52.0));
        let width = |t: ClipTarget| match () {
            _ if self.compact => small,
            _ if Self::is_icon(t) => px(52.0),
            _ => px(30.0 + 8.4 * Self::title(t, true).chars().count() as f32),
        };
        let (left, right) = match self.open.and_then(|id| clips.find(id)) {
            Some(Clip { id, body, .. }) => {
                let mut left = vec![ClipTarget::Back, ClipTarget::Paste(*id)];
                if !body.is_picture() {
                    left.push(ClipTarget::TypeOut(*id));
                }
                left.push(ClipTarget::Pin(*id));
                (left, vec![ClipTarget::Close, ClipTarget::Delete(*id)])
            }
            None => (Filter::ALL.map(ClipTarget::Filter).to_vec(), vec![ClipTarget::Close, ClipTarget::Clear]),
        };
        let mut header = Vec::new();
        let mut x = area.x + side;
        for t in left {
            header.push((t, Rect::new(x, y, width(t), h)));
            x += width(t) + gap;
        }
        let mut x = area.right() - side;
        for t in right {
            x -= width(t);
            header.push((t, Rect::new(x, y, width(t), h)));
            x -= gap;
        }
        self.header = header;
    }

    fn arrange_cards(&mut self, clips: &Clips) {
        let px = |d: f32| (d * self.scale).round();
        let gap = px(8.0);
        let columns = ((self.body.w / self.scale / 300.0) as usize).max(1);
        let w = ((self.body.w - gap * (columns - 1) as f32) / columns as f32).floor();
        let h = px(if self.tight { COMPACT_CARD_H } else { CARD_H });
        let shown = clips.list.iter().filter(|c| self.filter.shows(c));
        self.cards = shown
            .enumerate()
            .map(|(i, c)| {
                let (column, row) = ((i % columns) as f32, (i / columns) as f32);
                Card { id: c.id, at: Rect::new(self.body.x + (w + gap) * column, self.body.y + (h + gap) * row, w, h) }
            })
            .collect();
        let rows = self.cards.len().div_ceil(columns) as f32;
        self.scroll.limit(rows * (h + gap) - gap - self.body.h);
    }

    fn is_icon(t: ClipTarget) -> bool {
        matches!(t, ClipTarget::Close | ClipTarget::Back)
    }

    /// What stands for a button where there is no room for its title.
    pub fn icon(t: ClipTarget) -> &'static str {
        match t {
            ClipTarget::Filter(Filter::All) => "\u{F0E2}",
            ClipTarget::Filter(Filter::Text) => "\u{E8D2}",
            ClipTarget::Filter(Filter::Pictures) => "\u{E8B9}",
            ClipTarget::Filter(Filter::Pinned) | ClipTarget::Pin(_) => "\u{E718}",
            ClipTarget::Clear | ClipTarget::Delete(_) => "\u{E74D}",
            ClipTarget::Paste(_) => "\u{E77F}",
            ClipTarget::TypeOut(_) => "\u{E765}",
            ClipTarget::Open(_) => "\u{E740}",
            ClipTarget::Close | ClipTarget::Back => Self::title(t, false),
        }
    }

    pub fn title(t: ClipTarget, sure: bool) -> &'static str {
        match t {
            ClipTarget::Close => "\u{E8BB}",
            ClipTarget::Back => "\u{E72B}",
            ClipTarget::Filter(f) => f.title(),
            ClipTarget::Clear if sure => "Clear all?",
            ClipTarget::Clear => "Clear",
            ClipTarget::Paste(_) => "Paste",
            ClipTarget::TypeOut(_) => "Type it out",
            ClipTarget::Pin(_) => "Unpin",
            ClipTarget::Open(_) => "Open",
            ClipTarget::Delete(_) => "Delete",
        }
    }

    /// The cards that can be seen, where they are now.
    pub fn visible(&self) -> impl Iterator<Item = (u64, Rect)> + '_ {
        self.cards
            .iter()
            .map(|c| (c.id, Rect { y: c.at.y - self.scroll.at.round(), ..c.at }))
            .filter(|(_, r)| r.bottom() > self.body.y && r.y < self.body.bottom())
    }

    /// The lines of an open text that can be seen, and where the first one goes.
    pub fn visible_rows(&self) -> (&[(usize, usize)], f32) {
        let row = (ROW_H * self.scale).round();
        let first = ((self.scroll.at / row) as usize).min(self.rows.len());
        let last = (first + (self.body.h / row) as usize + 2).min(self.rows.len());
        (&self.rows[first..last], self.body.y + (10.0 * self.scale).round() + first as f32 * row - self.scroll.at.round())
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<ClipTarget> {
        if let Some((t, _)) = self.header.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(*t);
        }
        if self.open.is_some() || !self.body.contains(x, y) {
            return None;
        }
        let (id, at) = self.visible().find(|(_, r)| r.contains(x, y))?;
        let s = self.scale;
        Some(match () {
            _ if Card::pin(at, s).contains(x, y) => ClipTarget::Pin(id),
            _ if Card::open(at, s).contains(x, y) => ClipTarget::Open(id),
            _ => ClipTarget::Paste(id),
        })
    }
}

/// Cuts a text into pieces of at most `columns` characters. Long texts take a moment here and
/// none at all when scrolling.
fn wrapped(text: &str, columns: usize) -> Vec<(usize, usize)> {
    let mut rows = Vec::new();
    let mut start = 0;
    let mut column = 0;
    let mut space = None;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            rows.push((start, i));
            (start, column, space) = (i + 1, 0, None);
            continue;
        }
        let wide = if c == '\t' { 4 } else { 1 };
        if column + wide > columns && i > start {
            // Break after a space if there is one, but do not leave a very short line.
            let cut = space.filter(|at| at - start > columns / 2).unwrap_or(i);
            rows.push((start, cut));
            column = text[cut..i].chars().count();
            (start, space) = (cut, None);
        }
        column += wide;
        if c == ' ' {
            space = Some(i + 1);
        }
    }
    if start < text.len() || rows.is_empty() {
        rows.push((start, text.len()));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Body {
        Body::Text(s.into())
    }

    fn picture(n: u8) -> Body {
        let small = Pixels { width: 1, height: 1, data: vec![n; 4] };
        Body::Picture(Picture { png: vec![n; 9].into(), width: 1600, height: 2560, small: small.into() })
    }

    fn shown(c: &Clips) -> Vec<&str> {
        c.list.iter().map(|c| if c.body.is_picture() { "[picture]" } else { &c.preview }).collect()
    }

    #[test]
    fn copying_again_moves_a_clip_to_the_front() {
        let mut c = Clips::default();
        for s in ["a", "b", "a"] {
            c.add(text(s), 10);
        }
        c.add(picture(1), 10);
        c.add(picture(1), 10);
        assert_eq!(shown(&c), ["[picture]", "a", "b"]);
    }

    #[test]
    fn old_clips_make_way_but_pinned_ones_stay() {
        let mut c = Clips::default();
        c.add(text("keep me"), 3);
        c.list[0].file = Some("x".into());
        for i in 0..9 {
            c.add(text(&i.to_string()), 3);
        }
        assert_eq!(shown(&c), ["8", "7", "6", "keep me"]);
        c.clear();
        assert_eq!(shown(&c), ["keep me"]);
    }

    #[test]
    fn huge_clips_push_out_others_but_are_kept_themselves() {
        let mut c = Clips::default();
        c.add(text("small"), 50);
        c.add(text(&"x".repeat(BUDGET + 1)), 50);
        assert_eq!(c.list.len(), 1);
        assert!(c.list[0].note.ends_with("MB"), "{}", c.list[0].note);
    }

    #[test]
    fn pinned_clips_come_back() {
        let mut c = Clips::default();
        c.add(text("new"), 5);
        c.restore(vec![("1.txt".into(), text("old")), ("2.txt".into(), text("new"))]);
        assert_eq!(shown(&c), ["new", "old"]);
        assert!(c.list.iter().all(Clip::pinned));
    }

    #[test]
    fn previews_and_notes_say_what_it_is() {
        assert_eq!(preview("\n\n\t\tfn main() {\n\t\t\tok();\n\t\t}\n"), "fn main() {\n    ok();\n}");
        assert_eq!(text("hello").note(), "5 characters");
        assert_eq!(text(&"line\n".repeat(1204)).note(), "1,204 lines");
        assert_eq!(picture(0).note(), "1600 × 2560");
    }

    #[test]
    fn wrapping_loses_nothing() {
        let source = "a long line that has to be broken somewhere\n\nüñí\tcode\n".repeat(40) + &"x".repeat(300);
        let rows = wrapped(&source, 20);
        let mut at = 0;
        for (a, b) in &rows {
            assert!(source[at..*a].chars().all(|c| c == '\n'), "lost {:?}", &source[at..*a]);
            assert!(source[*a..*b].chars().count() <= 20);
            at = *b;
        }
        assert_eq!(at, source.len());
        assert_eq!(wrapped("", 20), [(0, 0)]);
    }

    #[test]
    fn a_very_long_text_is_quick() {
        let source = "127.0.0.1 - GET /index.html 200 some more words here\n".repeat(200_000); // 10 MB
        let t = std::time::Instant::now();
        assert_eq!(wrapped(&source, 80).len(), 200_000);
        assert!(t.elapsed().as_millis() < 2500, "{:?}", t.elapsed());
    }

    #[test]
    fn everything_on_the_page_can_be_touched() {
        let mut c = Clips::default();
        for i in 0..40 {
            c.add(text(&format!("clip {i}")), 50);
        }
        // The last ones are between the halves of the split keyboard.
        let areas = [(0.0, 0.0, 1600.0, 510.0), (0.0, 0.0, 2560.0, 508.0), (0.0, 0.0, 850.0, 650.0), (560.0, 65.0, 460.0, 446.0), (600.0, 65.0, LEAST_W * 1.25, 446.0), (0.0, 65.0, 850.0, 220.0), (0.0, 300.0, 1600.0, 230.0)];
        for (x, y, w, h) in areas {
            let area = Rect::new(x, y, w, h);
            let mut p = ClipPage::new(&c, area, 1.25);
            let header = |p: &ClipPage| {
                for (t, r) in &p.header {
                    assert_eq!(p.hit(r.center().0, r.center().1), Some(*t), "{t:?} at {w}");
                    assert!(r.x >= area.x && r.right() <= area.right() && r.y >= area.y, "{t:?} at {w}");
                    assert!(r.w / 10.8 >= 5.4, "{t:?} at {w} is {}", r.w);
                }
            };
            header(&p);
            assert!(p.scroll.max > 0.0);
            let last = p.cards.last().unwrap().id;
            assert!(!p.visible().any(|(id, _)| id == last));
            p.scroll.at = p.scroll.max;
            let (id, at) = p.visible().last().unwrap();
            assert_eq!(id, last);
            assert!(at.bottom() <= area.bottom() && at.right() <= area.right() && at.x >= area.x);
            let (x, y) = Card::content(at, 1.25).center();
            assert_eq!(p.hit(x, y), Some(ClipTarget::Paste(last)));
            let (x, y) = Card::pin(at, 1.25).center();
            assert_eq!(p.hit(x, y), Some(ClipTarget::Pin(last)));
            p.open = Some(last);
            p.fit(&c, area, 1.25);
            header(&p);
        }
    }
}
