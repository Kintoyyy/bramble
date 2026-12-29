//! Follows the word being typed: suggestions, fixing typos, and learning from both.
//!
//! Only text boxes that say they are one get any of this. In terminals, remote sessions, code
//! editors and password boxes nothing is suggested, corrected or remembered.

use crate::helper::{Helper, Kind};
use bramble::layout::Layout;
use bramble::settings::{Item, Settings};
use bramble::words::{Tap, Words, is_wordlike, like_typed, meant, split_end};
use std::time::Duration;

/// How long a correction may wait for the text box to confirm what is in it.
const BOX_PATIENCE: Duration = Duration::from_millis(120);
/// How long a space may wait for the dictionary, if it has not answered before.
const WORD_PATIENCE: Duration = Duration::from_millis(40);
const SAVE_EVERY: u32 = 25;

/// Replace the last `back` characters with `text`.
#[derive(Debug, PartialEq)]
pub struct Edit {
    pub back: usize,
    pub text: String,
}

struct Fixed {
    text: String,
    taps: Vec<Tap>,
}

pub struct Typing {
    pub helper: Helper,
    pub words: Words,
    pub kind: Kind,
    /// Everything typed since the last space.
    taps: Vec<Tap>,
    /// Number of the current state, to recognise late answers.
    id: u32,
    spelling: Option<(bool, Vec<String>)>,
    pub strip: Vec<String>,
    pub marked: Option<usize>,
    /// How likely each letter is to come next.
    next: [f32; 26],
    /// The last word was corrected and nothing has been typed since.
    fixed: Option<Fixed>,
    /// Last letter, to learn from once it is clear that it was not a mistake.
    fresh: Option<Tap>,
    /// Letter that was just deleted; the one typed instead shows what it was meant to be.
    slip: Option<Tap>,
    finished: u32,
}

fn text(taps: &[Tap]) -> String {
    taps.iter().map(|t| if t.upper { t.ch.to_ascii_uppercase() } else { t.ch }).collect()
}

fn words_file() -> Option<std::path::PathBuf> {
    Some(Settings::folder()?.join("words.txt"))
}

/// Moves the learned offset towards what a tap turned out to mean.
fn learn_tap(s: &mut Settings, l: &Layout, tap: &Tap, letter: char, weight: f32) {
    if s.on(Item::Learn)
        && let Some((right, dx, dy)) = l.offset_from(letter, tap.x, tap.y)
        && dx.abs() < 1.6
        && dy.abs() < 1.6
    {
        s.aim.learn(right, letter, dx, dy, weight);
    }
}

impl Typing {
    pub fn new(helper: Helper) -> Self {
        let learned = words_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        Self {
            helper,
            words: Words::new(&learned),
            kind: Kind::Nothing,
            taps: Vec::new(),
            id: 0,
            spelling: None,
            strip: Vec::new(),
            marked: None,
            next: [0.0; 26],
            fixed: None,
            fresh: None,
            slip: None,
            finished: 0,
        }
    }

    pub fn save(&mut self) {
        if std::mem::take(&mut self.words.changed)
            && let Some(p) = words_file()
        {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, self.words.save_text());
        }
    }

    fn helps(&self, s: &Settings) -> bool {
        self.kind == Kind::Text && (s.on(Item::Suggest) || s.on(Item::Correct))
    }

    /// How much closer a letter counts because it is likely to come next.
    pub fn bonus(&self, ch: char) -> f32 {
        if ch.is_ascii_lowercase() { self.next[ch as usize - 'a' as usize].sqrt() } else { 0.0 }
    }

    pub fn typed(&mut self, tap: Tap, s: &mut Settings, l: &Layout) {
        self.fixed = None;
        if let Some(slip) = self.slip.take() {
            // "x, delete, c": the x was meant to be a c, if they are neighbours.
            if slip.ch != tap.ch && slip.near.iter().any(|(c, _)| *c == tap.ch) {
                learn_tap(s, l, &slip, tap.ch, 3.0);
            }
        } else if let Some(good) = self.fresh.take() {
            learn_tap(s, l, &good, good.ch, 1.0);
        }
        // Not even where the taps land is remembered from a password.
        self.fresh = (tap.ch.is_ascii_lowercase() && self.kind != Kind::Secret).then(|| tap.clone());
        if self.helps(s) {
            self.taps.push(tap);
            self.changed(s);
        }
    }

    /// Backspace. Right after a correction it brings back what was typed instead.
    pub fn deleted(&mut self, s: &Settings) -> Option<Edit> {
        if let Some(Fixed { text: fixed, taps }) = self.fixed.take() {
            let typed = text(&taps);
            self.words.learn(&text(split_end(&taps).0), true); // so do not correct it again
            self.taps = taps;
            self.changed(s);
            return Some(Edit { back: fixed.chars().count() + 1, text: typed });
        }
        self.slip = self.fresh.take();
        self.taps.pop();
        self.changed(s);
        None
    }

    /// A space is about to be typed.
    pub fn finish(&mut self, s: &mut Settings, l: &Layout) -> Option<Edit> {
        if let Some(good) = self.fresh.take() {
            learn_tap(s, l, &good, good.ch, 1.0);
        }
        let taps = std::mem::take(&mut self.taps);
        let spelling = self.spelling.take();
        self.forget();
        let (word, end) = split_end(&taps);
        if !self.helps(s) || !is_wordlike(word) {
            return None;
        }
        let fix = if s.on(Item::Correct) {
            // Usually the answer came in while the word was being typed.
            let (known, words) = spelling
                .unwrap_or_else(|| (self.helper.knows(text(word), WORD_PATIENCE).unwrap_or(true), Vec::new()));
            self.words.fix(word, known, &words, s.caution())
        } else {
            None
        };
        let Some(fix) = fix else {
            if s.on(Item::Learn) {
                self.words.learn(&text(word), false);
                self.count();
            }
            return None;
        };
        if self.helper.in_place(text(&taps), BOX_PATIENCE) != Some(true) {
            return None; // the cursor is somewhere else, or there is no telling
        }
        self.accept(word, &fix, s, l);
        let fixed = fix + &text(end);
        let back = taps.len();
        self.fixed = Some(Fixed { text: fixed.clone(), taps });
        Some(Edit { back, text: fixed })
    }

    /// A suggestion was tapped.
    pub fn pick(&mut self, i: usize, s: &mut Settings, l: &Layout) -> Option<Edit> {
        let picked = self.strip.get(i)?.clone();
        let taps = std::mem::take(&mut self.taps);
        self.forget();
        let typed = text(&taps);
        let (word, end) = split_end(&taps);
        if self.helper.in_place(typed, BOX_PATIENCE) == Some(false) {
            return None;
        }
        self.accept(word, &picked, s, l);
        if s.on(Item::Learn) || picked == text(word) {
            self.words.learn(&picked, picked == text(word));
            self.count();
        }
        Some(Edit { back: taps.len(), text: format!("{picked}{} ", text(end)) })
    }

    fn accept(&mut self, taps: &[Tap], word: &str, s: &mut Settings, l: &Layout) {
        for (tap, letter) in meant(taps, word) {
            if tap.ch != letter {
                learn_tap(s, l, tap, letter, 3.0);
            }
        }
    }

    fn count(&mut self) {
        self.finished += 1;
        if self.finished % SAVE_EVERY == 0 {
            self.save();
        }
    }

    /// The cursor may be anywhere now.
    pub fn forget(&mut self) {
        self.taps.clear();
        self.strip.clear();
        self.marked = None;
        self.next = [0.0; 26];
        self.fixed = None;
        self.slip = None;
        self.spelling = None;
        self.id = self.id.wrapping_add(1);
    }

    fn changed(&mut self, s: &Settings) {
        self.id = self.id.wrapping_add(1);
        self.spelling = None;
        self.next = [0.0; 26];
        if self.helps(s) && is_wordlike(&self.taps) {
            self.next = self.words.next_letters(&self.taps.iter().map(|t| t.ch).collect::<String>());
            if self.taps.len() > 1 {
                self.helper.spell(self.id, text(split_end(&self.taps).0));
            }
        }
        self.suggest(s);
    }

    /// The dictionary answered.
    pub fn spelled(&mut self, id: u32, known: bool, words: Vec<String>, s: &Settings) {
        if id == self.id {
            self.spelling = Some((known, words));
            self.suggest(s);
        }
    }

    fn suggest(&mut self, s: &Settings) {
        self.strip.clear();
        self.marked = None;
        let (word, _) = split_end(&self.taps);
        if !self.helps(s) || !s.on(Item::Suggest) || word.len() < 2 || !is_wordlike(word) {
            return;
        }
        let none = Vec::new();
        let (known, extra) = self.spelling.as_ref().map_or((true, &none), |(k, w)| (*k, w));
        let typed = text(word);
        let fix = if s.on(Item::Correct) { self.words.fix(word, known, extra, s.caution()) } else { None };
        let guesses = self.words.guesses(word, extra).into_iter().map(|g| like_typed(&g.text, word));
        let mut others = guesses.filter(|g| *g != typed && Some(g) != fix.as_ref());
        self.strip = match &fix {
            Some(fix) => [typed.clone(), fix.clone()].into_iter().chain(others.next()).collect(),
            None => others.by_ref().take(2).collect(),
        };
        if fix.is_some() {
            self.marked = Some(1);
        } else if !self.strip.is_empty() {
            self.strip.insert(0, typed);
        }
    }
}
