//! Works out which word was meant from where the taps landed, and learns this person's words.
//!
//! Every tap remembers the letters near it and how far off each one was. A word is likely if
//! its letters are close to the taps and people (this one above all) use it often. Extra,
//! missing and swapped letters are allowed at a price.
//!
//! Nothing here knows about windows: `app` decides where help is wanted (never in terminals,
//! remote sessions or password boxes) and only feeds it what was typed there.

use std::collections::HashMap;

const COMMON: &str = include_str!("words.txt");

// Prices, on the same scale as `Layout::miss_cost`, where a neighbouring key costs about 2.8.
const FAR_LETTER: f32 = 7.0;
const EXTRA: f32 = 4.4;
const EXTRA_DOUBLE: f32 = 2.6;
const MISSING: f32 = 4.0;
const MISSING_DOUBLE: f32 = 2.2;
const MISSING_APOSTROPHE: f32 = 0.6;
const SWAPPED: f32 = 2.6;
/// Offering a longer word than was typed so far.
const UNFINISHED: f32 = 1.4;
const UNFINISHED_LETTER: f32 = 0.22;
/// How much rarity counts against a word.
const RARITY: f32 = 0.55;

/// Uses after which an unknown word is taken to be a real one.
const KNOWN_AFTER: u32 = 3;
const MAX_LEARNED: usize = 3000;

#[derive(Clone, Debug, PartialEq)]
pub struct Tap {
    /// What was typed, in lower case.
    pub ch: char,
    pub upper: bool,
    /// Letters this tap may have been meant for, with their price.
    pub near: Vec<(char, f32)>,
    pub x: f32,
    pub y: f32,
}

impl Tap {
    fn price(&self, letter: char) -> f32 {
        if self.ch == letter {
            // Slightly off still means this letter, but a neighbour may be closer.
            return self.near.iter().find(|(c, _)| *c == letter).map_or(0.0, |(_, p)| p.min(1.2));
        }
        self.near.iter().find(|(c, _)| *c == letter).map_or(FAR_LETTER, |(_, p)| *p)
    }
}

struct Entry {
    text: String,
    /// Lower case, as compared against taps.
    chars: Vec<char>,
    rank: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    pub text: String,
    /// Price of the taps alone, without how common the word is.
    pub taps: f32,
    pub total: f32,
    /// Longer than what was typed.
    pub unfinished: bool,
}

/// What a guess is for.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    /// Words this may be or become.
    Any,
    /// The word is finished, so letters that are not there are missing.
    Finished,
}

pub struct Words {
    common: Vec<Entry>,
    /// Lower-case word to how often it was used here.
    learned: HashMap<String, u32>,
    learned_entries: Vec<Entry>,
    pub changed: bool,
}

fn entry(text: &str, rank: f32) -> Entry {
    Entry { text: text.into(), chars: text.to_lowercase().chars().collect(), rank }
}

fn is_plain_word(s: &str) -> bool {
    (2..=24).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphabetic() || c == '\'') && !s.starts_with('\'')
}

impl Words {
    /// `learned` is a file written by `save_text`.
    pub fn new(learned: &str) -> Self {
        let mut common: Vec<Entry> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (i, w) in COMMON.split_whitespace().enumerate() {
            if seen.insert(w) {
                common.push(entry(w, i as f32));
            }
        }
        let learned = learned
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter(|(w, _)| is_plain_word(w))
            .filter_map(|(w, n)| Some((w.to_lowercase(), n.trim().parse().ok()?)))
            .collect();
        let mut words = Self { common, learned, learned_entries: Vec::new(), changed: false };
        words.refresh();
        words
    }

    /// Rare unknown words stay in memory: they may be typos, or something private.
    pub fn save_text(&self) -> String {
        let mut all: Vec<_> = self.learned.iter().filter(|(_, n)| **n >= KNOWN_AFTER).collect();
        all.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        all.iter().take(MAX_LEARNED).map(|(w, n)| format!("{w} {n}\n")).collect()
    }

    pub fn forget(&mut self) {
        self.learned.clear();
        self.refresh();
        self.changed = true;
    }

    fn refresh(&mut self) {
        let is_common = |w: &str| self.common.iter().any(|e| e.chars.iter().copied().eq(w.chars()));
        self.learned_entries = self
            .learned
            .iter()
            .filter(|(w, n)| **n >= KNOWN_AFTER && !is_common(w))
            .map(|(w, _)| entry(w, 400.0))
            .collect();
    }

    /// Counts a finished word. `certain` when the person insisted on it.
    pub fn learn(&mut self, word: &str, certain: bool) {
        if !is_plain_word(word) {
            return;
        }
        let word = word.to_lowercase();
        let n = self.learned.entry(word).or_default();
        let was = *n;
        *n = (*n + if certain { KNOWN_AFTER } else { 1 }).min(10_000);
        self.changed = true;
        if was < KNOWN_AFTER && *n >= KNOWN_AFTER {
            self.refresh();
        }
    }

    pub fn knows(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        self.learned.get(&word).is_some_and(|n| *n >= KNOWN_AFTER)
            || self.common.iter().any(|e| e.chars.iter().copied().eq(word.chars()))
    }

    fn rarity(&self, e: &Entry) -> f32 {
        let used = self.learned.get(e.text.to_lowercase().as_str()).copied().unwrap_or(0) as f32;
        // Using a word a few times makes it as likely as a very common one.
        (RARITY * (e.rank / (1.0 + used) + 12.0).ln()).max(1.0)
    }

    /// The likeliest words for these taps, best first. `extra` are words from the Windows
    /// spelling dictionary, which knows far more of them but not how common they are.
    pub fn guesses(&self, taps: &[Tap], extra: &[String]) -> Vec<Guess> {
        self.ranked(taps, extra, Want::Any)
    }

    fn ranked(&self, taps: &[Tap], extra: &[String], want: Want) -> Vec<Guess> {
        if taps.is_empty() {
            return Vec::new();
        }
        let extra: Vec<Entry> = extra.iter().filter(|w| is_plain_word(w)).map(|w| entry(w, 5000.0)).collect();
        let mut out: Vec<Guess> = Vec::new();
        let mut table = Vec::new();
        for e in self.common.iter().chain(&self.learned_entries).chain(&extra) {
            let (n, m) = (taps.len(), e.chars.len());
            if m + 2 < n || (n < 3 && m > n + 6) {
                continue;
            }
            // A word starts with the letter that was hit, or one right next to it.
            if taps[0].price(e.chars[0]) >= FAR_LETTER && taps.get(1).is_none_or(|t| t.price(e.chars[0]) > 1.2) {
                continue;
            }
            let (whole, begun) = compare(taps, &e.chars, &mut table);
            let unfinished = want == Want::Any && n >= 2 && begun < whole;
            let price = if unfinished { begun } else { whole };
            if price > 3.0 + 1.3 * n as f32 {
                continue;
            }
            let g = Guess { text: e.text.clone(), taps: price, total: price + self.rarity(e), unfinished };
            match out.iter_mut().find(|o| o.text.eq_ignore_ascii_case(&g.text)) {
                Some(o) if o.total > g.total => *o = g,
                Some(_) => {}
                None => out.push(g),
            }
        }
        out.sort_by(|a, b| a.total.total_cmp(&b.total));
        out.truncate(8);
        out
    }

    /// The word to put in place of a finished one, if it is clearly a typo.
    /// `known`: whether the Windows dictionary accepts what was typed.
    /// `caution`: 1 is normal, more needs more certainty.
    pub fn fix(&self, taps: &[Tap], known: bool, extra: &[String], caution: f32) -> Option<String> {
        let typed: String = taps.iter().map(|t| t.ch).collect();
        if typed == "i" && !taps[0].upper {
            return Some("I".into());
        }
        if known || taps.len() < 3 && !matches!(&typed[..], "im" | "ive" | "id") || self.knows(&typed) {
            return None;
        }
        let mut ranked = self.ranked(taps, extra, Want::Finished).into_iter();
        let best = ranked.next()?;
        // Short words have many neighbours, so they need to be closer.
        let limit = (1.1 * taps.len() as f32).min(9.0) / caution;
        let clear = ranked.next().is_none_or(|second| second.total - best.total > 0.45 * caution);
        (best.taps <= limit && clear).then(|| like_typed(&best.text, taps))
    }

    /// How likely each letter is to come next, 0 to 1, given a word's beginning.
    pub fn next_letters(&self, begun: &str) -> [f32; 26] {
        let mut weight = [0.0f32; 26];
        let begun: Vec<char> = begun.chars().collect();
        for e in self.common.iter().chain(&self.learned_entries) {
            if e.chars.len() > begun.len() && e.chars.starts_with(&begun) {
                let c = e.chars[begun.len()];
                if c.is_ascii_lowercase() {
                    weight[c as usize - 'a' as usize] += (-self.rarity(e)).exp();
                }
            }
        }
        let sum: f32 = weight.iter().sum();
        if sum > 0.0 {
            weight.iter_mut().for_each(|w| *w /= sum);
        }
        weight
    }
}

/// Capitals the way they were typed.
pub fn like_typed(word: &str, taps: &[Tap]) -> String {
    let letters = taps.iter().filter(|t| t.ch.is_ascii_alphabetic());
    let shouting = letters.clone().count() >= 2 && letters.clone().all(|t| t.upper);
    if shouting {
        return word.to_uppercase();
    }
    let mut chars = word.chars();
    match (taps.first(), chars.next()) {
        (Some(t), Some(first)) if t.upper => first.to_uppercase().chain(chars).collect(),
        _ => word.into(),
    }
}

/// Price of having meant `word` with these taps, and of having only begun to type it.
fn compare(taps: &[Tap], word: &[char], table: &mut Vec<f32>) -> (f32, f32) {
    let (n, m) = (taps.len(), word.len());
    let at = |i: usize, j: usize| i * (m + 1) + j;
    table.clear();
    table.resize((n + 1) * (m + 1), f32::MAX);
    table[0] = 0.0;
    for i in 0..=n {
        for j in 0..=m {
            let mut best = table[at(i, j)];
            if i > 0 && j > 0 {
                best = best.min(table[at(i - 1, j - 1)] + taps[i - 1].price(word[j - 1]));
            }
            if i > 0 {
                let doubled = i > 1 && taps[i - 1].ch == taps[i - 2].ch;
                best = best.min(table[at(i - 1, j)] + if doubled { EXTRA_DOUBLE } else { EXTRA });
            }
            if j > 0 {
                let price = match word[j - 1] {
                    '\'' => MISSING_APOSTROPHE,
                    c if j > 1 && word[j - 2] == c => MISSING_DOUBLE,
                    _ => MISSING,
                };
                best = best.min(table[at(i, j - 1)] + price);
            }
            if i > 1 && j > 1 && taps[i - 1].ch == word[j - 2] && taps[i - 2].ch == word[j - 1] {
                best = best.min(table[at(i - 2, j - 2)] + SWAPPED);
            }
            table[at(i, j)] = best;
        }
    }
    let begun = (n..m)
        .map(|j| table[at(n, j)] + UNFINISHED + UNFINISHED_LETTER * (m - j) as f32)
        .fold(f32::MAX, f32::min);
    (table[at(n, m)], begun)
}

/// Which letter each tap was meant for, when the word is simply letters for taps.
pub fn meant<'a>(taps: &'a [Tap], word: &str) -> Vec<(&'a Tap, char)> {
    let chars: Vec<char> = word.to_lowercase().chars().filter(|c| *c != '\'').collect();
    if chars.len() != taps.len() {
        return Vec::new();
    }
    taps.iter().zip(chars).filter(|(t, c)| c.is_ascii_lowercase() && t.price(*c) < FAR_LETTER).collect()
}

/// Splits trailing punctuation off a finished word: "helo," is a word and a comma.
pub fn split_end(taps: &[Tap]) -> (&[Tap], &[Tap]) {
    let end = taps.iter().rposition(|t| t.ch.is_ascii_alphabetic()).map_or(0, |i| i + 1);
    taps.split_at(end)
}

/// Whether this could be an ordinary word: letters, or a punctuation key right next to one
/// that was probably meant ("g;ass"). Paths, numbers and addresses are left alone.
pub fn is_wordlike(taps: &[Tap]) -> bool {
    !taps.is_empty()
        && taps.iter().all(|t| {
            t.ch.is_ascii_alphabetic()
                || t.ch == '\''
                || (matches!(t.ch, ';' | ',' | '[') && t.near.iter().any(|(_, p)| *p < 4.0))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aim::Aim;
    use crate::layout::{Layout, Target};
    use crate::settings::Settings;

    fn keyboard() -> Layout {
        Layout::new(&Settings::default(), false, 1600.0, 520.0, 1600.0, 1.25)
    }

    /// Taps on the middle of each key.
    fn typed(text: &str) -> Vec<Tap> {
        let l = keyboard();
        text.chars()
            .map(|c| {
                let k = l.keys.iter().find(|k| k.key.char() == Some(c.to_ascii_lowercase())).unwrap();
                let (x, y) = k.face.center();
                let near = l.letters_near(x, y, &Aim::default());
                Tap { ch: c.to_ascii_lowercase(), upper: c.is_ascii_uppercase(), near, x, y }
            })
            .collect()
    }

    fn fixed(text: &str) -> String {
        let taps = typed(text);
        let words = Words::new("");
        assert!(is_wordlike(&taps), "{text}");
        words.fix(&taps, false, &[], 1.0).unwrap_or(text.into())
    }

    #[test]
    fn fixes_the_typos_from_real_messages() {
        for (typo, word) in [
            ("g;ass", "glass"),
            ("app;e", "apple"),
            ("anu,ation", "animation"),
            ("settngs", "settings"),
            ("transparemt", "transparent"),
            ("keyvoard", "keyboard"),
            ("trackpadd", "trackpad"),
            ("shoul", "should"),
            ("learmimg", "learning"),
            ("automaticly", "automatically"),
            ("replave", "replace"),
            ("teh", "the"),
            ("dont", "don't"),
            ("im", "I'm"),
            ("i", "I"),
            ("Serber", "Server"),
        ] {
            assert_eq!(fixed(typo), word, "{typo}");
        }
    }

    #[test]
    fn leaves_real_words_names_and_nonsense_alone() {
        for word in ["glass", "the", "from", "nginx", "kubectl", "xqzv", "Nabu", "lol"] {
            assert_eq!(fixed(word), word);
        }
        assert_eq!(Words::new("").fix(&typed("tge"), true, &[], 1.0), None, "the Windows dictionary has a say");
    }

    #[test]
    fn paths_numbers_and_addresses_are_not_words() {
        for text in ["/etc", "a1", "x=2", "example.com", "well-known"] {
            assert!(!is_wordlike(&typed(text)), "{text}");
        }
        let taps = typed("helo,");
        let (word, end) = split_end(&taps);
        assert_eq!((word.len(), end.len()), (4, 1));
    }

    #[test]
    fn uses_words_from_the_windows_dictionary() {
        let taps = typed("photosynthesiz");
        assert_eq!(Words::new("").fix(&taps, false, &["photosynthesis".into()], 1.0).as_deref(), Some("photosynthesis"));
    }

    #[test]
    fn learns_words_and_stops_correcting_them() {
        let mut w = Words::new("");
        let taps = typed("nabi");
        for _ in 0..2 {
            w.learn("nabi", false);
        }
        assert!(!w.knows("nabi"), "may still be a typo");
        assert!(!w.save_text().contains("nabi"), "and is not written down");
        w.learn("nabi", false);
        assert!(w.knows("nabi"));
        assert_eq!(w.fix(&taps, false, &[], 1.0), None);
        assert_eq!(w.fix(&typed("nabo"), false, &[], 1.0).as_deref(), Some("nabi"), "learned words are used as well");
        let again = Words::new(&w.save_text());
        assert!(again.knows("nabi"));
    }

    #[test]
    fn insisting_once_is_enough() {
        let mut w = Words::new("");
        assert!(w.fix(&typed("teh"), false, &[], 1.0).is_some());
        w.learn("teh", true);
        assert_eq!(w.fix(&typed("teh"), false, &[], 1.0), None);
    }

    #[test]
    fn never_learns_anything_with_digits_or_symbols() {
        let mut w = Words::new("");
        for secret in ["hunter2", "p@ss", "a", "192.168.1.1"] {
            w.learn(secret, true);
        }
        assert_eq!(w.save_text(), "");
    }

    #[test]
    fn suggests_how_a_word_goes_on() {
        let w = Words::new("");
        let texts: Vec<String> = w.guesses(&typed("serv"), &[]).into_iter().map(|g| g.text).collect();
        assert!(texts.iter().take(3).any(|t| t == "server" || t == "serve"), "{texts:?}");
        let next = w.next_letters("keyboar");
        assert!(next[3] > 0.99, "only d can follow");
    }

    #[test]
    fn capitals_are_kept() {
        assert_eq!(like_typed("hello", &typed("Helo")), "Hello");
        assert_eq!(like_typed("hello", &typed("HELO")), "HELLO");
        assert_eq!(like_typed("I'm", &typed("im")), "I'm");
    }

    /// The whole chain with a shaky finger that lands a little to the right.
    #[test]
    fn together_they_remove_most_typos() {
        let l = keyboard();
        let text = "the server is running and the keyboard should adjust the screen because people want \
                    to access remote files from their tablet without looking at every single letter they type";
        let run = |help: bool| {
            let mut seed = 11u32;
            let mut shake = |spread: f32| {
                let mut sum = 0.0;
                for _ in 0..6 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    sum += (seed >> 16) as f32 / 65536.0 - 0.5;
                }
                sum * spread
            };
            let words = Words::new("");
            let mut aim = Aim::default();
            let mut wrong = 0;
            for word in std::iter::repeat_n(text, 4).flat_map(str::split_whitespace) {
                let mut taps: Vec<Tap> = Vec::new();
                for c in word.chars() {
                    let k = l.keys.iter().find(|k| k.key.char() == Some(c)).unwrap();
                    let (cx, cy) = k.face.center();
                    let (x, y) = (cx + (0.2 + shake(0.30)) * k.hit.w, cy + (0.1 + shake(0.22)) * k.hit.h);
                    let begun: String = taps.iter().map(|t| t.ch).collect();
                    let next = words.next_letters(&begun);
                    let bonus = |c: char| if c.is_ascii_lowercase() { next[c as usize - 97].sqrt() } else { 0.0 };
                    let hit = if help { l.aimed(x, y, &aim, bonus) } else { l.hit(x, y) };
                    let Some(Target::Key(i)) = hit else { continue };
                    let Some(ch) = l.keys[i].key.char() else { continue };
                    if help && let Some((right, dx, dy)) = l.offset_from(ch, x, y) {
                        aim.learn(right, ch, dx, dy, 1.0);
                    }
                    taps.push(Tap { ch, upper: false, near: l.letters_near(x, y, &aim), x, y });
                }
                let mut got: String = taps.iter().map(|t| t.ch).collect();
                if help && is_wordlike(&taps) {
                    got = words.fix(&taps, false, &[], 1.0).unwrap_or(got);
                }
                wrong += (got != word) as usize;
            }
            wrong
        };
        let (without, with) = (run(false), run(true));
        println!("wrong words out of {}: {without} without help, {with} with", text.split_whitespace().count() * 4);
        assert!(without >= 20, "the finger should be shaky enough to matter: {without}");
        assert!(with * 5 <= without, "{without} wrong words became {with}");
    }
}
