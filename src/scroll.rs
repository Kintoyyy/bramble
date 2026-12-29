//! A list that follows the finger and rolls on when let go. Time is in milliseconds.

/// How quickly rolling slows down.
const FADE_MS: f32 = 325.0;
/// Pixels per millisecond below which it has stopped.
const STILL: f32 = 0.03;

#[derive(Clone, Debug, Default)]
pub struct Scroll {
    /// How much is scrolled out of view at the top, in pixels.
    pub at: f32,
    pub max: f32,
    speed: f32,
    last: f64,
    held: bool,
}

impl Scroll {
    pub fn limit(&mut self, max: f32) {
        self.max = max.max(0.0);
        self.at = self.at.clamp(0.0, self.max);
    }

    /// A finger landed.
    pub fn hold(&mut self, now: f64) {
        (self.speed, self.last, self.held) = (0.0, now, true);
    }

    /// The finger went `by` pixels down.
    pub fn drag(&mut self, by: f32, now: f64) {
        let ms = (now - self.last).clamp(1.0, 50.0) as f32;
        self.speed += (-by / ms - self.speed) * 0.5;
        self.last = now;
        self.at = (self.at - by).clamp(0.0, self.max);
    }

    pub fn release(&mut self, now: f64) {
        self.held = false;
        if now - self.last > 60.0 {
            self.speed = 0.0; // it rested before lifting
        }
        self.last = now;
    }

    pub fn busy(&self) -> bool {
        !self.held && self.speed.abs() > STILL
    }

    pub fn advance(&mut self, now: f64) {
        if !self.busy() {
            return;
        }
        let ms = (now - self.last).clamp(0.0, 50.0) as f32;
        self.last = now;
        let to = self.at + self.speed * ms;
        self.at = to.clamp(0.0, self.max);
        self.speed = if self.at == to { self.speed * (-ms / FADE_MS).exp() } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flick() -> Scroll {
        let mut s = Scroll::default();
        s.limit(5000.0);
        s.hold(0.0);
        for i in 1..=6 {
            s.drag(-20.0, i as f64 * 8.0);
        }
        s
    }

    #[test]
    fn a_flick_rolls_on_and_stops() {
        let mut s = flick();
        assert_eq!(s.at, 120.0);
        assert!(!s.busy(), "not while the finger is down");
        s.release(50.0);
        let mut t = 50.0;
        while s.busy() {
            t += 8.0;
            s.advance(t);
            assert!(t < 4000.0, "never stops");
        }
        assert!(s.at > 400.0, "{}", s.at);
    }

    #[test]
    fn resting_before_lifting_does_not_roll() {
        let mut s = flick();
        s.release(400.0);
        assert!(!s.busy());
    }

    #[test]
    fn stays_within_its_ends() {
        let mut s = flick();
        s.limit(200.0);
        s.release(50.0);
        for i in 0..100 {
            s.advance(50.0 + i as f64 * 8.0);
        }
        assert_eq!(s.at, 200.0);
        s.drag(9999.0, 2000.0);
        assert_eq!(s.at, 0.0);
    }
}
