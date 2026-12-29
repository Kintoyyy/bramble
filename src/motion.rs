//! Animation state. Time comes in as milliseconds, so this can be tested without a screen.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    Off,
    /// Keys fade; no bounce, no ripples.
    Subtle,
    #[default]
    Lively,
}

const RIPPLE_MS: f64 = 460.0;
const TRAIL_MS: f64 = 320.0;
const ENTER_MS: f64 = 260.0;
/// Extra delay for the things furthest from where the entrance starts.
const ENTER_SPREAD_MS: f64 = 170.0;
const LEAVE_MS: f64 = 130.0;

/// How far a key is pressed: 0 at rest, 1 down, slightly negative while bouncing back.
struct Spring {
    key: usize,
    value: f32,
    speed: f32,
    down: bool,
}

pub struct Ripple {
    pub x: f32,
    pub y: f32,
    start: f64,
    /// 0 to 1.
    pub age: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Still,
    Entering { x: f32, y: f32, start: f64 },
    Leaving { start: f64 },
}

pub struct Fx {
    pub level: Motion,
    springs: Vec<Spring>,
    pub ripples: Vec<Ripple>,
    /// Recent trackpad positions with their age, 0 to 1.
    pub trail: Vec<Ripple>,
    scene: Scene,
    last: f64,
}

impl Fx {
    pub fn new(level: Motion) -> Self {
        Self { level, springs: Vec::new(), ripples: Vec::new(), trail: Vec::new(), scene: Scene::Still, last: 0.0 }
    }

    pub fn clear(&mut self) {
        *self = Self { last: self.last, ..Self::new(self.level) };
    }

    pub fn press(&mut self, key: usize, x: f32, y: f32, now: f64) {
        self.wake(now);
        // Show the press at once; only the bounce takes time.
        let value = if self.level == Motion::Off { 1.0 } else { 0.7 };
        match self.springs.iter_mut().find(|s| s.key == key) {
            Some(s) => (s.value, s.down) = (s.value.max(value), true),
            None => self.springs.push(Spring { key, value, speed: 0.0, down: true }),
        }
        if self.level == Motion::Lively {
            self.ripples.push(Ripple { x, y, start: now, age: 0.0 });
        }
    }

    pub fn release(&mut self, key: usize, now: f64) {
        self.wake(now);
        if self.level == Motion::Off {
            self.springs.retain(|s| s.key != key);
        }
        for s in self.springs.iter_mut().filter(|s| s.key == key) {
            s.down = false;
        }
    }

    pub fn trace(&mut self, x: f32, y: f32, now: f64) {
        if self.level == Motion::Lively {
            self.wake(now);
            self.trail.push(Ripple { x, y, start: now, age: 0.0 });
        }
    }

    /// Everything flies in, starting around this point.
    pub fn enter(&mut self, x: f32, y: f32, now: f64) {
        self.clear();
        self.last = now;
        if self.level != Motion::Off {
            self.scene = Scene::Entering { x, y, start: now };
        }
    }

    /// Returns false when there is nothing to wait for.
    pub fn leave(&mut self, now: f64) -> bool {
        if self.level != Motion::Off {
            self.scene = Scene::Leaving { start: now };
        }
        self.level != Motion::Off
    }

    pub fn leaving(&self) -> bool {
        matches!(self.scene, Scene::Leaving { .. })
    }

    /// 0 to 1 while leaving.
    pub fn left(&self) -> f32 {
        match self.scene {
            Scene::Leaving { start } => ((self.last - start) / LEAVE_MS).clamp(0.0, 1.0) as f32,
            _ => 0.0,
        }
    }

    pub fn entering(&self) -> bool {
        matches!(self.scene, Scene::Entering { .. })
    }

    /// How far something at this position has arrived, 0 to 1. `reach` is the window's size.
    pub fn arrival(&self, x: f32, y: f32, reach: f32) -> f32 {
        let Scene::Entering { x: ox, y: oy, start } = self.scene else { return 1.0 };
        let spread = if self.level == Motion::Lively { ENTER_SPREAD_MS } else { 0.0 };
        let delay = ((x - ox).hypot(y - oy) / reach).min(1.0) as f64 * spread;
        let t = ((self.last - start - delay) / ENTER_MS).clamp(0.0, 1.0) as f32;
        1.0 - (1.0 - t).powi(3)
    }

    pub fn pressed(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.springs.iter().map(|s| (s.key, s.value))
    }

    fn wake(&mut self, now: f64) {
        if !self.busy() {
            self.last = now;
        }
    }

    pub fn busy(&self) -> bool {
        self.springs.iter().any(|s| !s.down || s.value < 0.995 || s.speed.abs() > 0.05)
            || !self.ripples.is_empty()
            || !self.trail.is_empty()
            || self.scene != Scene::Still
    }

    /// Moves everything on to `now`.
    pub fn advance(&mut self, now: f64) {
        let elapsed = (now - self.last).clamp(0.0, 64.0);
        self.last = self.last.max(now);
        let (stiffness, damping) = match self.level {
            Motion::Lively => (900.0, 34.0),
            _ => (900.0, 60.0),
        };
        // Small fixed steps keep the spring stable however late a frame is.
        let steps = (elapsed / 4.0).ceil() as usize;
        for s in &mut self.springs {
            for _ in 0..steps {
                let dt = (elapsed / steps as f64 / 1000.0) as f32;
                let target = if s.down { 1.0 } else { 0.0 };
                s.speed += (stiffness * (target - s.value) - damping * s.speed) * dt;
                s.value += s.speed * dt;
            }
        }
        self.springs.retain(|s| s.down || s.value.abs() > 0.01 || s.speed.abs() > 0.2);
        for (list, life) in [(&mut self.ripples, RIPPLE_MS), (&mut self.trail, TRAIL_MS)] {
            for r in list.iter_mut() {
                r.age = ((now - r.start) / life).clamp(0.0, 1.0) as f32;
            }
            list.retain(|r| r.age < 1.0);
        }
        if let Scene::Entering { start, .. } = self.scene
            && now - start > ENTER_MS + ENTER_SPREAD_MS
        {
            self.scene = Scene::Still;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(fx: &mut Fx, from: f64, ms: f64) -> Vec<f32> {
        let mut seen = Vec::new();
        let mut t = from;
        while t < from + ms {
            t += 16.0;
            fx.advance(t);
            seen.push(fx.pressed().next().map_or(0.0, |(_, v)| v));
        }
        seen
    }

    #[test]
    fn a_press_shows_at_once_and_settles_down() {
        let mut fx = Fx::new(Motion::Lively);
        fx.press(3, 0.0, 0.0, 1000.0);
        assert!(fx.pressed().next().unwrap().1 >= 0.7);
        run(&mut fx, 1000.0, 600.0);
        assert!((fx.pressed().next().unwrap().1 - 1.0).abs() < 0.02);
        assert!(!fx.busy(), "a held key must not keep the screen redrawing");
    }

    #[test]
    fn a_release_bounces_then_everything_stops() {
        let mut fx = Fx::new(Motion::Lively);
        fx.press(3, 0.0, 0.0, 1000.0);
        fx.advance(1040.0);
        fx.release(3, 1040.0);
        let seen = run(&mut fx, 1040.0, 900.0);
        assert!(seen.iter().any(|v| *v < -0.01), "lively keys overshoot");
        assert!(seen.iter().all(|v| (-0.4..=1.3).contains(v)));
        assert!(!fx.busy() && fx.pressed().next().is_none());
    }

    #[test]
    fn subtle_does_not_bounce_or_ripple() {
        let mut fx = Fx::new(Motion::Subtle);
        fx.press(3, 0.0, 0.0, 0.0);
        fx.release(3, 30.0);
        assert!(fx.ripples.is_empty());
        assert!(run(&mut fx, 30.0, 500.0).iter().all(|v| *v > -0.02));
    }

    #[test]
    fn off_means_off() {
        let mut fx = Fx::new(Motion::Off);
        fx.press(1, 0.0, 0.0, 0.0);
        assert!(!fx.busy());
        fx.release(1, 10.0);
        assert!(fx.pressed().next().is_none());
        fx.enter(0.0, 0.0, 20.0);
        assert!(!fx.busy() && !fx.leave(30.0));
    }

    #[test]
    fn the_entrance_spreads_out_and_ends() {
        let mut fx = Fx::new(Motion::Lively);
        fx.enter(0.0, 0.0, 0.0);
        fx.advance(120.0);
        assert!(fx.arrival(0.0, 0.0, 1000.0) > fx.arrival(900.0, 0.0, 1000.0));
        fx.advance(500.0);
        assert!(!fx.busy());
        assert_eq!(fx.arrival(900.0, 0.0, 1000.0), 1.0);
    }

    #[test]
    fn a_late_frame_does_not_explode() {
        let mut fx = Fx::new(Motion::Lively);
        fx.press(1, 0.0, 0.0, 0.0);
        fx.advance(5000.0);
        assert!(fx.pressed().next().unwrap().1.abs() < 2.0);
    }
}
