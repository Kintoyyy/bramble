//! Command keys: buttons of one's own that type a saved command, and the page they are on. It
//! takes the place of the trackpad, so that the keys can fill in a new one.

use crate::clips::{COMPACT_W, HEADER_H, LOW_H};
use crate::layout::Rect;
use crate::scroll::Scroll;
use std::path::Path;

/// Stands for the Enter key in the file.
const ENTER: &str = "<Enter>";
const INTRO: &str = "# Command keys of Bramble, one on each line: name = command\n# <Enter> presses Enter. Do not keep passwords here: anyone who can open this file can read them.\n";
pub const MOST: usize = 60;
/// Longer than this is not a name, or not a command.
const LONGEST_NAME: usize = 40;
const LONGEST: usize = 4000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub name: String,
    /// Every line break in it presses Enter.
    pub text: String,
}

impl Saved {
    /// All of it on one line.
    pub fn preview(&self) -> String {
        self.text.trim_end_matches('\n').replace('\n', " \u{23CE} ").replace('\t', " ").chars().take(160).collect()
    }

    pub fn enters(&self) -> bool {
        self.text.ends_with('\n')
    }
}

pub fn read(text: &str) -> Vec<Saved> {
    let line = |l: &str| {
        let (name, command) = l.split_once('=')?;
        let command = command.strip_prefix(' ').unwrap_or(command).replace(ENTER, "\n");
        let name: String = name.trim().chars().take(LONGEST_NAME).collect();
        (!name.is_empty() && !command.trim().is_empty()).then_some(Saved { name, text: command })
    };
    text.lines().map(str::trim_start).filter(|l| !l.starts_with('#')).filter_map(line).take(MOST).collect()
}

pub fn write(list: &[Saved]) -> String {
    let lines = list.iter().map(|c| format!("{} = {}\n", c.name, c.text.replace('\n', ENTER)));
    INTRO.to_string() + &lines.collect::<String>()
}

pub fn load(path: &Path) -> Vec<Saved> {
    std::fs::read_to_string(path).map(|t| read(&t)).unwrap_or_default()
}

pub fn save(list: &[Saved], path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Never half a file, whatever happens in the middle of it.
    let new = path.with_extension("new");
    std::fs::write(&new, write(list))?;
    std::fs::rename(new, path)
}

// ---- filling one in ------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Field {
    #[default]
    Name,
    Text,
}

/// A command that is being written or changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// Which one it is; None is a new one.
    pub of: Option<usize>,
    pub name: String,
    pub text: String,
    /// Whether to press Enter after it.
    pub enter: bool,
    pub field: Field,
    /// In bytes.
    pub caret: usize,
    /// "Delete" was tapped once.
    pub sure: bool,
}

impl Draft {
    /// A new one, with a command to begin with if there is one.
    pub fn new(text: &str) -> Self {
        let mut d = Self { enter: true, ..Self::default() };
        d.field = Field::Text;
        d.insert(text);
        (d.field, d.caret) = (Field::Name, 0);
        d
    }

    pub fn of(i: usize, c: &Saved) -> Self {
        let text = c.text.strip_suffix('\n').unwrap_or(&c.text).to_string();
        Self { of: Some(i), name: c.name.clone(), caret: text.len(), text, enter: c.enters(), field: Field::Text, sure: false }
    }

    pub fn value(&self, field: Field) -> &str {
        if field == Field::Name { &self.name } else { &self.text }
    }

    fn now(&mut self) -> &mut String {
        if self.field == Field::Name { &mut self.name } else { &mut self.text }
    }

    pub fn insert(&mut self, text: &str) {
        let name = self.field == Field::Name;
        let room = if name { LONGEST_NAME } else { LONGEST }.saturating_sub(self.value(self.field).chars().count());
        let fits = |c: &char| if name { !c.is_control() && *c != '=' } else { !c.is_control() || matches!(c, '\n' | '\t') };
        let text: String = text.chars().filter(fits).take(room).collect();
        let at = self.caret;
        self.now().insert_str(at, &text);
        self.caret += text.len();
    }

    fn before(&self) -> Option<usize> {
        self.value(self.field)[..self.caret].char_indices().next_back().map(|(i, _)| i)
    }

    fn after(&self) -> Option<usize> {
        self.value(self.field)[self.caret..].chars().next().map(|c| self.caret + c.len_utf8())
    }

    pub fn backspace(&mut self) {
        if let Some(at) = self.before() {
            self.now().remove(at);
            self.caret = at;
        }
    }

    pub fn delete(&mut self) {
        if self.after().is_some() {
            let at = self.caret;
            self.now().remove(at);
        }
    }

    pub fn left(&mut self) {
        self.caret = self.before().unwrap_or(0);
    }

    pub fn right(&mut self) {
        self.caret = self.after().unwrap_or(self.caret);
    }

    pub fn home(&mut self) {
        self.caret = 0;
    }

    pub fn end(&mut self) {
        self.caret = self.value(self.field).len();
    }

    pub fn go_to(&mut self, field: Field) {
        self.field = field;
        self.end();
    }

    /// Puts the cursor before this character, counted from the start.
    pub fn place(&mut self, character: usize) {
        self.caret = self.value(self.field).char_indices().nth(character).map_or(self.value(self.field).len(), |(i, _)| i);
    }

    /// The part of a field that shows if there is room for so many characters: which character
    /// it starts with, its text, and how many characters are before the cursor in there.
    pub fn window(&self, field: Field, room: usize) -> (usize, String, usize) {
        let value = self.value(field);
        let caret = if field == self.field { value[..self.caret].chars().count() } else { 0 };
        let start = (caret + 1).saturating_sub(room);
        let show = |c: char| if c == '\n' { '\u{23CE}' } else if c == '\t' { ' ' } else { c };
        (start, value.chars().skip(start).take(room).map(show).collect(), caret - start)
    }

    /// What it is once it is done; None if there is nothing to type yet.
    pub fn finished(&self) -> Option<Saved> {
        if self.text.trim().is_empty() {
            return None;
        }
        // Without a name it is called what it does.
        let first = self.text.trim_start().lines().next().unwrap_or_default();
        let name = if self.name.trim().is_empty() { first.replace('=', " ") } else { self.name.trim().to_string() };
        let name = name.chars().take(LONGEST_NAME).collect::<String>().trim_start_matches(['#', ' ']).trim_end().to_string();
        let name = if name.is_empty() { "Command".into() } else { name };
        Some(Saved { name, text: self.text.trim_end_matches('\n').to_string() + if self.enter { "\n" } else { "" } })
    }
}

// ---- the page ------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandTarget {
    Close,
    New,
    Run(usize),
    Edit(usize),
    // While one is open:
    Cancel,
    Save,
    Delete,
    /// One place further up or down the list.
    Earlier,
    Later,
    Field(Field),
    Enter,
}

pub struct CommandPage {
    pub scale: f32,
    /// Too narrow for words: the buttons at the top are icons.
    pub compact: bool,
    pub draft: Option<Draft>,
    pub scroll: Scroll,
    pub title: Rect,
    pub header: Vec<(CommandTarget, Rect)>,
    pub body: Rect,
    /// Before scrolling.
    pub cards: Vec<Rect>,
    pub fields: [Rect; 2],
    /// The row with the switch.
    pub enter: Rect,
}

const CARD_H: f32 = 64.0;
const EDIT_W: f32 = 48.0;
/// Of what is typed into a field, and the width of its letters relative to that.
pub const FIELD_TEXT: f32 = 15.0;
const MONO: f32 = 0.586;

impl CommandPage {
    pub fn new(list: &[Saved], area: Rect, scale: f32) -> Self {
        let empty = Rect::default();
        let mut p = Self {
            scale,
            compact: false,
            draft: None,
            scroll: Scroll::default(),
            title: empty,
            header: Vec::new(),
            body: empty,
            cards: Vec::new(),
            fields: [empty; 2],
            enter: empty,
        };
        p.fit(list, area, scale);
        p
    }

    /// Lays everything out for this part of the window and these commands.
    pub fn fit(&mut self, list: &[Saved], area: Rect, scale: f32) {
        self.scale = scale;
        self.compact = area.w < COMPACT_W * scale;
        let px = |d: f32| (d * scale).round();
        let side = px(if self.compact { 6.0 } else { 12.0 });
        let low = area.h < LOW_H * scale;
        let head = px(if self.compact || low { 50.0 } else { HEADER_H });
        self.body = Rect::new(area.x + side, area.y + head, area.w - 2.0 * side, area.h - head - px(8.0));
        self.draft = self.draft.take().filter(|d| d.of.is_none_or(|i| i < list.len()));
        self.cards.clear();
        self.arrange_header(list, Rect { h: head, ..area });
        if self.draft.is_some() { self.arrange_draft() } else { self.arrange_cards(list.len()) }
    }

    fn arrange_header(&mut self, list: &[Saved], head: Rect) {
        let px = |d: f32| (d * self.scale).round();
        let side = px(if self.compact { 4.0 } else { 12.0 });
        let r = Rect { y: head.y + px(3.0), h: head.h - px(6.0), ..head };
        let width = |t: CommandTarget| match t {
            CommandTarget::Close | CommandTarget::Cancel | CommandTarget::Earlier | CommandTarget::Later => px(48.0),
            _ if self.compact => px(48.0),
            _ => px(104.0),
        };
        // From the right.
        let targets: &[CommandTarget] = match self.draft.as_ref().map(|d| d.of) {
            None => &[CommandTarget::Close, CommandTarget::New],
            Some(None) => &[CommandTarget::Save],
            Some(Some(_)) if list.len() > 1 => &[CommandTarget::Save, CommandTarget::Delete, CommandTarget::Later, CommandTarget::Earlier],
            Some(Some(_)) => &[CommandTarget::Save, CommandTarget::Delete],
        };
        let mut x = head.right() - side;
        self.header = targets
            .iter()
            .map(|t| {
                x -= width(*t);
                (*t, Rect { x, w: width(*t), ..r })
            })
            .collect();
        let mut left = head.x + side;
        if self.draft.is_some() {
            self.header.push((CommandTarget::Cancel, Rect { x: left, w: width(CommandTarget::Cancel), ..r }));
            left += width(CommandTarget::Cancel);
        }
        self.title = Rect { x: left + px(6.0), w: (x - left - px(12.0)).max(0.0), ..r };
    }

    fn arrange_cards(&mut self, count: usize) {
        let px = |d: f32| (d * self.scale).round();
        let gap = px(6.0);
        let columns = ((self.body.w / px(250.0)) as usize).max(1);
        let w = ((self.body.w - gap * (columns - 1) as f32) / columns as f32).floor();
        let h = px(CARD_H);
        self.cards = (0..count)
            .map(|i| {
                let (column, row) = ((i % columns) as f32, (i / columns) as f32);
                Rect::new(self.body.x + (w + gap) * column, self.body.y + (h + gap) * row, w, h)
            })
            .collect();
        let rows = count.div_ceil(columns) as f32;
        self.scroll.limit(rows * (h + gap) - gap - self.body.h);
    }

    fn arrange_draft(&mut self) {
        let px = |d: f32| (d * self.scale).round();
        self.scroll = Scroll::default();
        let (b, gap) = (self.body, px(6.0));
        if self.compact {
            let h = ((b.h - 2.0 * gap) / 3.0).floor().min(px(60.0));
            let row = |i: usize| Rect { y: b.y + (h + gap) * i as f32, h, ..b };
            (self.fields, self.enter) = ([row(0), row(1)], row(2));
        } else {
            let h = ((b.h - gap) / 2.0).floor().min(px(60.0));
            let name = Rect { w: (b.w * 0.3).round(), h, ..b };
            let text = Rect { x: name.right() + gap, w: b.w - name.w - gap, ..name };
            (self.fields, self.enter) = ([name, text], Rect { y: b.y + h + gap, h, ..b });
        }
    }

    /// The part of a field where its text is.
    pub fn line(field: Rect, s: f32) -> Rect {
        let label = (field.h * 0.40).min(22.0 * s);
        Rect::new(field.x + 12.0 * s, field.y + label, field.w - 24.0 * s, field.h - label - 4.0 * s)
    }

    /// Width of a letter in there, and how many of them fit.
    pub fn letters(field: Rect, s: f32) -> (f32, usize) {
        let w = (FIELD_TEXT * s).round() * MONO;
        (w, ((Self::line(field, s).w / w) as usize).max(4))
    }

    /// Whether that letter of the field was touched, counted from the start of its value.
    pub fn letter_at(&self, field: Field, x: f32) -> usize {
        let r = self.fields[field as usize];
        let (w, room) = Self::letters(r, self.scale);
        let start = self.draft.as_ref().map_or(0, |d| d.window(field, room).0);
        start + ((x - Self::line(r, self.scale).x) / w).round().max(0.0) as usize
    }

    pub fn edit(card: Rect, s: f32) -> Rect {
        Rect { x: card.right() - EDIT_W * s, w: EDIT_W * s, ..card }
    }

    /// The cards that can be seen, where they are now.
    pub fn visible(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let up = |r: &Rect| Rect { y: r.y - self.scroll.at.round(), ..*r };
        self.cards.iter().map(up).enumerate().filter(|(_, r)| r.bottom() > self.body.y && r.y < self.body.bottom())
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<CommandTarget> {
        if let Some((t, _)) = self.header.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(*t);
        }
        if !self.body.contains(x, y) {
            return None;
        }
        if self.draft.is_some() {
            return match () {
                _ if self.fields[0].contains(x, y) => Some(CommandTarget::Field(Field::Name)),
                _ if self.fields[1].contains(x, y) => Some(CommandTarget::Field(Field::Text)),
                _ if self.enter.contains(x, y) => Some(CommandTarget::Enter),
                _ => None,
            };
        }
        let (i, at) = self.visible().find(|(_, r)| r.contains(x, y))?;
        Some(if Self::edit(at, self.scale).contains(x, y) { CommandTarget::Edit(i) } else { CommandTarget::Run(i) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Layout, Mode, window_size};
    use crate::settings::{Item, Settings};

    fn saved(name: &str, text: &str) -> Saved {
        Saved { name: name.into(), text: text.into() }
    }

    #[test]
    fn the_file_keeps_every_character() {
        let list = vec![
            saved("Logs", "docker compose logs -f --tail 100\n"),
            saved("Both", "cd /srv\ngit pull\n"),
            saved("Regex", r"grep -E '^a\n=b' C:\temp\x"),
            saved("Quiet", " history -c\t#x"),
        ];
        assert_eq!(read(&write(&list)), list);
        assert_eq!(read("\n# note = no\nnothing\n = empty\nvoid = \n  Uptime=uptime <Enter>\n"), [saved("Uptime", "uptime \n")]);
        assert_eq!(read(&"a = b\n".repeat(100)).len(), MOST);
    }

    #[test]
    fn it_is_replaced_as_a_whole() {
        let path = std::env::temp_dir().join(format!("bramble-commands-{}.txt", std::process::id()));
        for n in [3, 1] {
            let list = vec![saved("One", "ls\n"); n];
            save(&list, &path).unwrap();
            assert_eq!(load(&path), list);
        }
        std::fs::remove_file(&path).unwrap();
        assert!(!path.with_extension("new").exists());
        assert_eq!(load(&path), []);
    }

    #[test]
    fn a_draft_can_be_written_and_corrected() {
        let mut d = Draft::new("");
        d.insert("Up=time");
        assert_eq!((d.name.as_str(), d.finished()), ("Uptime", None));
        d.go_to(Field::Text);
        for c in ["h", "é", "l", "x"] {
            d.insert(c);
        }
        d.backspace();
        d.left();
        d.left();
        d.delete();
        d.insert("e");
        assert_eq!((d.text.as_str(), d.caret), ("hel", 2));
        d.end();
        d.right();
        d.insert("p");
        d.home();
        d.backspace();
        assert_eq!(d.finished(), Some(saved("Uptime", "help\n")));
        d.enter = false;
        d.name.clear();
        assert_eq!(d.finished(), Some(saved("help", "help")));
        d.place(2);
        assert_eq!(d.caret, 2);
        d.place(99);
        assert_eq!(d.caret, 4);
    }

    #[test]
    fn changing_one_begins_with_what_it_is() {
        for c in [saved("Two", "a\nb\n"), saved("None", "sudo ")] {
            assert_eq!(Draft::of(0, &c).finished(), Some(c));
        }
        assert_eq!(Draft::new("a=b # x\n").finished(), Some(saved("a b # x", "a=b # x\n")));
        assert_eq!(Draft::new("# note\n").finished().unwrap().name, "note", "names that would be lost in the file");
    }

    #[test]
    fn the_cursor_always_shows() {
        let mut d = Draft::new("");
        d.go_to(Field::Text);
        d.insert("0123456789\n");
        assert_eq!(d.window(Field::Text, 5), (7, "789\u{23CE}".into(), 4));
        d.home();
        assert_eq!(d.window(Field::Text, 5), (0, "01234".into(), 0));
        assert_eq!(d.window(Field::Name, 5), (0, String::new(), 0));
    }

    #[test]
    fn everything_can_be_touched_wherever_it_opens() {
        let list = vec![saved("Uptime", "uptime\n"); 9];
        for (mode, screen, place) in [
            (Mode::Full, (1600, 2560), 0),
            (Mode::Full, (2560, 1600), 0),
            (Mode::Full, (1600, 2560), 2),
            (Mode::Split, (1600, 2560), 0),
            (Mode::Split, (2560, 1600), 0),
            (Mode::Mini, (1600, 2560), 0),
        ] {
            let s = Settings { mode, clips: true, ..Settings::default() }.with(Item::Place, place);
            let (w, h) = window_size(&s, screen.0, screen.1, 1.25);
            let area = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25).side.unwrap();
            let mut p = CommandPage::new(&list, area, 1.25);
            let big = |r: Rect, name: &str| assert!(r.w / 10.8 >= 5.5 && r.h / 10.8 >= 4.6, "{name} is {r:?} in {mode:?} {screen:?}");
            for i in 0..list.len() {
                let r = p.cards[i];
                p.scroll.at = (r.bottom() - p.body.bottom()).clamp(0.0, p.scroll.max).ceil();
                let edit = CommandPage::edit(r, 1.25);
                big(edit, "edit");
                let (x, y) = edit.center();
                assert_eq!(p.hit(x, y - p.scroll.at), Some(CommandTarget::Edit(i)));
                assert_eq!(p.hit(r.x + 20.0, y - p.scroll.at), Some(CommandTarget::Run(i)));
            }
            for draft in [None, Some(Draft::new("")), Some(Draft::of(3, &list[3]))] {
                p.draft = draft.clone();
                p.fit(&list, area, 1.25);
                for (i, (t, r)) in p.header.iter().enumerate() {
                    big(*r, "header");
                    let (x, y) = r.center();
                    assert_eq!(p.hit(x, y), Some(*t));
                    assert!(r.x >= area.x && r.right() <= area.right());
                    assert!(p.header[..i].iter().all(|(_, o)| o.right() <= r.x + 1.0 || r.right() <= o.x + 1.0), "{t:?} overlaps in {mode:?}");
                }
                if draft.is_some() {
                    for (t, r) in [
                        (CommandTarget::Field(Field::Name), p.fields[0]),
                        (CommandTarget::Field(Field::Text), p.fields[1]),
                        (CommandTarget::Enter, p.enter),
                    ] {
                        big(r, "field");
                        let (x, y) = r.center();
                        assert_eq!(p.hit(x, y), Some(t));
                        assert!(r.bottom() <= p.body.bottom() + 1.0, "{t:?} in {mode:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_tap_puts_the_cursor_there() {
        let list = [saved("Logs", "docker compose logs\n")];
        let mut p = CommandPage::new(&list, Rect::new(1000.0, 60.0, 420.0, 440.0), 1.25);
        p.draft = Some(Draft::of(0, &list[0]));
        p.fit(&list, Rect::new(1000.0, 60.0, 420.0, 440.0), 1.25);
        let (w, _) = CommandPage::letters(p.fields[1], 1.25);
        let x = CommandPage::line(p.fields[1], 1.25).x;
        p.draft.as_mut().unwrap().home();
        assert_eq!(p.letter_at(Field::Text, x + 7.0 * w + 1.0), 7);
        assert_eq!(p.letter_at(Field::Text, x - 40.0), 0);
    }
}
