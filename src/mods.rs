//! Touch-friendly modifiers.
//!
//! Tap once: applies to the next key. Tap twice: locked until tapped again.
//! Hold with one finger while tapping another key: works like a real keyboard.
//! The OS only sees a modifier go down when a key or click actually uses it, so
//! tapping Alt on its own never opens a menu bar by accident.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Shift,
    Ctrl,
    Alt,
    Win,
    /// Handled entirely by us; never sent to the OS.
    Fn,
}

const ALL: [Mod; 5] = [Mod::Shift, Mod::Ctrl, Mod::Alt, Mod::Win, Mod::Fn];
const DOUBLE_TAP_MS: u32 = 400;
const LONG_HOLD_MS: u32 = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Latch {
    #[default]
    Off,
    /// Waiting for the next key.
    Armed,
    /// The next key is down right now.
    InUse,
    Locked,
}

#[derive(Clone, Copy, Debug, Default)]
struct State {
    latch: Latch,
    fingers: u8,
    used_while_held: bool,
    pressed_at: u32,
    tapped_at: u32,
    sent: bool,
}

#[derive(Default)]
pub struct Mods([State; 5]);

impl Mods {
    pub fn active(&self, m: Mod) -> bool {
        let s = &self.0[m as usize];
        s.fingers > 0 || s.latch != Latch::Off
    }

    pub fn latch(&self, m: Mod) -> Latch {
        self.0[m as usize].latch
    }

    pub fn press(&mut self, m: Mod, now: u32) {
        let s = &mut self.0[m as usize];
        if s.fingers == 0 {
            s.used_while_held = false;
            s.pressed_at = now;
        }
        s.fingers += 1;
    }

    /// Returns true when the caller should send a plain tap of this key (Win opens Start).
    pub fn release(&mut self, m: Mod, now: u32) -> bool {
        let s = &mut self.0[m as usize];
        s.fingers = s.fingers.saturating_sub(1);
        if s.fingers > 0 || s.used_while_held || now.wrapping_sub(s.pressed_at) > LONG_HOLD_MS {
            return false;
        }
        if m == Mod::Win {
            return true;
        }
        let double = now.wrapping_sub(s.tapped_at) <= DOUBLE_TAP_MS;
        s.latch = match s.latch {
            Latch::Off => Latch::Armed,
            Latch::Armed if double => Latch::Locked,
            _ => Latch::Off,
        };
        s.tapped_at = now;
        false
    }

    /// A normal key or mouse button is about to go down.
    pub fn begin_key(&mut self) {
        for s in &mut self.0 {
            s.latch = match s.latch {
                Latch::InUse => Latch::Off, // already spent on the previous key
                Latch::Armed => Latch::InUse,
                other => other,
            };
            if s.fingers > 0 {
                s.used_while_held = true;
            }
        }
    }

    /// A normal key or mouse button came up.
    pub fn end_key(&mut self) {
        for s in &mut self.0 {
            if s.latch == Latch::InUse {
                s.latch = Latch::Off;
            }
        }
    }

    /// Drops everything, e.g. when the keyboard is hidden.
    pub fn reset(&mut self) {
        for s in &mut self.0 {
            *s = State { sent: s.sent, ..State::default() };
        }
    }

    /// Modifier events that bring the OS in line with us. Releases always come first.
    /// Presses are included only when `engage` is set.
    pub fn sync(&mut self, engage: bool) -> Vec<(Mod, bool)> {
        let mut out = Vec::new();
        for want in [false, true] {
            for m in ALL.into_iter().filter(|m| *m != Mod::Fn) {
                if self.active(m) == want && self.0[m as usize].sent != want && (engage || !want) {
                    self.0[m as usize].sent = want;
                    out.push((m, want));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(m: &mut Mods, k: Mod, t: u32) -> bool {
        m.press(k, t);
        m.release(k, t + 50)
    }

    #[test]
    fn single_tap_applies_to_one_key() {
        let mut m = Mods::default();
        tap(&mut m, Mod::Shift, 1000);
        assert!(m.sync(false).is_empty(), "nothing is sent until a key uses it");
        m.begin_key();
        assert_eq!(m.sync(true), [(Mod::Shift, true)]);
        m.end_key();
        assert_eq!(m.sync(false), [(Mod::Shift, false)]);
        m.begin_key();
        assert!(m.sync(true).is_empty());
    }

    #[test]
    fn fast_rollover_only_shifts_the_first_key() {
        let mut m = Mods::default();
        tap(&mut m, Mod::Shift, 1000);
        m.begin_key();
        m.sync(true);
        m.begin_key(); // second key lands before the first lifts
        assert_eq!(m.sync(true), [(Mod::Shift, false)]);
    }

    #[test]
    fn double_tap_locks_until_tapped_again() {
        let mut m = Mods::default();
        tap(&mut m, Mod::Ctrl, 1000);
        tap(&mut m, Mod::Ctrl, 1200);
        assert_eq!(m.latch(Mod::Ctrl), Latch::Locked);
        for _ in 0..3 {
            m.begin_key();
            m.end_key();
        }
        assert!(m.active(Mod::Ctrl));
        tap(&mut m, Mod::Ctrl, 3000);
        assert!(!m.active(Mod::Ctrl));
    }

    #[test]
    fn slow_second_tap_cancels() {
        let mut m = Mods::default();
        tap(&mut m, Mod::Shift, 1000);
        tap(&mut m, Mod::Shift, 2000);
        assert!(!m.active(Mod::Shift));
    }

    #[test]
    fn holding_alt_keeps_it_down_across_keys() {
        let mut m = Mods::default();
        m.press(Mod::Alt, 1000);
        m.begin_key();
        assert_eq!(m.sync(true), [(Mod::Alt, true)]);
        m.end_key();
        assert!(m.sync(false).is_empty(), "Alt+Tab, Tab needs Alt to stay down");
        m.begin_key();
        m.end_key();
        m.release(Mod::Alt, 1500);
        assert_eq!(m.sync(false), [(Mod::Alt, false)]);
        assert!(!m.active(Mod::Alt), "a used hold must not arm the modifier");
    }

    #[test]
    fn win_tap_opens_start_but_a_chord_does_not() {
        let mut m = Mods::default();
        assert!(tap(&mut m, Mod::Win, 1000));
        m.press(Mod::Win, 2000);
        m.begin_key();
        m.end_key();
        assert!(!m.release(Mod::Win, 2100));
    }

    #[test]
    fn fn_is_never_sent() {
        let mut m = Mods::default();
        tap(&mut m, Mod::Fn, 1000);
        m.begin_key();
        assert!(m.active(Mod::Fn) && m.sync(true).is_empty());
    }

    #[test]
    fn reset_releases_what_was_sent() {
        let mut m = Mods::default();
        m.press(Mod::Ctrl, 1000);
        m.begin_key();
        m.sync(true);
        m.reset();
        assert_eq!(m.sync(false), [(Mod::Ctrl, false)]);
    }
}
