//! Learns where taps really land.
//!
//! Fingers miss in a consistent direction: usually a little low, to one side depending on
//! the hand, and differently for keys that are a stretch away. Two running averages follow
//! that: one per hand, which learns quickly, and a small extra one per letter.
//! Offsets are fractions of a key.

const HAND_RATE: f32 = 0.05;
const LETTER_RATE: f32 = 0.06;
const HAND_MAX: (f32, f32) = (0.32, 0.28);
const LETTER_MAX: f32 = 0.16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    pub hands: [(f32, f32); 2],
    pub letters: [(f32, f32); 26],
}

fn index(ch: char) -> Option<usize> {
    ch.is_ascii_lowercase().then(|| ch as usize - 'a' as usize)
}

impl Aim {
    /// How far from the middle of the key for `ch` this person usually lands.
    pub fn miss(&self, right_hand: bool, ch: char) -> (f32, f32) {
        let (hx, hy) = self.hands[right_hand as usize];
        let (lx, ly) = index(ch).map_or((0.0, 0.0), |i| self.letters[i]);
        (hx + lx, hy + ly)
    }

    /// A tap meant for `ch` landed `dx, dy` away from the middle of its key. `weight` is 1 for
    /// a normal tap and more when it is certain what was meant, as after a correction.
    pub fn learn(&mut self, right_hand: bool, ch: char, dx: f32, dy: f32, weight: f32) {
        let (mx, my) = self.miss(right_hand, ch);
        // One wild tap must not throw everything off.
        let (ex, ey) = ((dx - mx).clamp(-0.6, 0.6) * weight, (dy - my).clamp(-0.6, 0.6) * weight);
        let step = |v: &mut f32, by: f32, max: f32| *v = (*v + by).clamp(-max, max);
        let hand = &mut self.hands[right_hand as usize];
        step(&mut hand.0, ex * HAND_RATE, HAND_MAX.0);
        step(&mut hand.1, ey * HAND_RATE, HAND_MAX.1);
        if let Some(i) = index(ch) {
            step(&mut self.letters[i].0, ex * LETTER_RATE, LETTER_MAX);
            step(&mut self.letters[i].1, ey * LETTER_RATE, LETTER_MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types on a row of keys one unit wide with a biased, shaky finger; returns wrong keys.
    fn type_with(aim: &mut Aim, bias: impl Fn(usize) -> f32, taps: usize, learn: bool) -> usize {
        let mut seed = 7u32;
        let mut shake = || {
            let mut sum = 0.0;
            for _ in 0..6 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                sum += (seed >> 16) as f32 / 65536.0 - 0.5;
            }
            sum * 0.2 // roughly normal, about 0.14 keys wide
        };
        let letter = |k: usize| (b'a' + k as u8) as char;
        (0..taps)
            .filter(|i| {
                let wanted = i * 5 % 9;
                let x = wanted as f32 + bias(wanted) + shake();
                let off = |k: usize| (x - k as f32 - aim.miss(true, letter(k)).0).abs();
                let hit = (0..9).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
                if learn {
                    aim.learn(true, letter(hit), x - hit as f32, 0.0, 1.0);
                }
                hit != wanted
            })
            .count()
    }

    #[test]
    fn learns_a_finger_that_lands_too_far_right() {
        let without = type_with(&mut Aim::default(), |_| 0.3, 1000, false);
        let mut aim = Aim::default();
        type_with(&mut aim, |_| 0.3, 150, true); // a few sentences
        let with = type_with(&mut aim, |_| 0.3, 1000, true);
        assert!(without > 60, "the bias should matter: {without}");
        assert!(with * 8 < without, "{without} mistakes became {with}");
    }

    #[test]
    fn learns_that_single_letters_differ() {
        // Every third key is a stretch and lands short, the rest are fine.
        let bias = |k: usize| if k % 3 == 0 { 0.36 } else { 0.0 };
        let without = type_with(&mut Aim::default(), bias, 1000, false);
        let mut aim = Aim::default();
        type_with(&mut aim, bias, 400, true);
        let with = type_with(&mut aim, bias, 1000, true);
        assert!(without > 40 && with * 2 < without, "{without} mistakes became {with}");
    }

    #[test]
    fn leaves_an_accurate_finger_alone() {
        let mut aim = Aim::default();
        type_with(&mut aim, |_| 0.0, 2000, true);
        assert!(aim.miss(true, 'd').0.abs() < 0.08, "{aim:?}");
        assert_eq!(aim.hands[0], (0.0, 0.0), "the other hand is separate");
    }

    #[test]
    fn never_drifts_out_of_the_key() {
        let mut aim = Aim::default();
        for _ in 0..2000 {
            aim.learn(false, 'a', 5.0, -5.0, 3.0);
        }
        let (x, y) = aim.miss(false, 'a');
        assert!(x < 0.5 && y > -0.5, "{x} {y}");
    }
}
