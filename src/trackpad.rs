//! Turns finger contacts on the trackpad into mouse output.
//!
//! One finger moves, tap clicks, tap-then-drag drags, two fingers scroll,
//! two-finger tap right-clicks. In select mode the first slide presses the left button
//! and keeps it down across finger lifts, so long selections do not need a long pad.
//!
//! Three things keep the pointer precise: slow movement is scaled down, shaky contacts are
//! smoothed, and the little jump a finger makes while lifting off is taken back.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Move(i32, i32),
    /// Wheel units (120 = one notch), already in Windows' sign convention.
    Scroll { vertical: i32, horizontal: i32 },
    Down(Button),
    Up(Button),
}

const TAP_MS: u32 = 220;
/// After a tap the button stays down this long, so a finger coming back can drag.
pub const TAP_HOLD_MS: u32 = 170;
const SLOP: f32 = 9.0;
/// Smallest wheel step sent; keeps scrolling smooth without flooding apps.
const WHEEL_STEP: f32 = 10.0;
/// Movement this shortly before lifting is a rolling fingertip, not a wish, if the finger
/// was resting before that.
const LIFT_MS: u32 = 60;
const LIFT_MAX: f32 = 14.0;
const REST_MS: u32 = 160;

/// How the trackpad behaves; from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// Pointer pixels per finger pixel at a normal pace.
    pub speed: f32,
    pub accelerate: bool,
    pub tap_click: bool,
    pub tap_drag: bool,
    pub scroll: f32,
    pub scroll_reversed: bool,
}

impl Default for Feel {
    fn default() -> Self {
        Self { speed: 0.75, accelerate: true, tap_click: true, tap_drag: true, scroll: 1.0, scroll_reversed: false }
    }
}

impl Feel {
    /// `pace` is in 96-DPI units per millisecond; a relaxed stroke is around 0.4.
    fn gain(&self, pace: f32) -> f32 {
        // Below a relaxed pace someone is aiming: down to half speed.
        let careful = 0.5 + 0.5 * (pace / 0.25).min(1.0);
        let hurry = if self.accelerate { ((pace - 0.5) / 2.0).clamp(0.0, 1.0) } else { 0.0 };
        self.speed * careful * (1.0 + 1.6 * hurry)
    }
}

#[derive(Clone, Copy)]
struct Finger {
    id: u32,
    x: f32,
    y: f32,
    x0: f32,
    y0: f32,
    t: u32,
    /// Smoothed position; the pointer follows this one.
    sx: f32,
    sy: f32,
    pace: f32,
}

#[derive(Default)]
pub struct Trackpad {
    pub scale: f32,
    pub feel: Feel,
    /// Pointer movement of the last moments: time and distance.
    recent: Vec<(u32, i32, i32)>,
    fingers: Vec<Finger>,
    started: u32,
    most_fingers: usize,
    moved: bool,
    /// The left button is down because of a tap.
    held: bool,
    release_at: Option<u32>,
    rest: (f32, f32),
    selecting: bool,
}

impl Trackpad {
    pub fn new(scale: f32, feel: Feel) -> Self {
        Self { scale, feel, ..Self::default() }
    }

    pub fn contacts(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.fingers.iter().map(|f| (f.x, f.y))
    }

    /// Whether `tick` has to be called later to finish a tap.
    pub fn pending(&self) -> bool {
        self.release_at.is_some()
    }

    pub fn down(&mut self, id: u32, x: f32, y: f32, t: u32) -> Vec<Out> {
        let mut out = Vec::new();
        if self.fingers.is_empty() {
            self.started = t;
            self.most_fingers = 0;
            self.moved = false;
            self.rest = (0.0, 0.0);
            self.recent.clear();
            self.release_at = None; // a finger is back: keep holding, this may be a drag
        }
        self.fingers.push(Finger { id, x, y, x0: x, y0: y, t, sx: x, sy: y, pace: 0.0 });
        self.most_fingers = self.most_fingers.max(self.fingers.len());
        if self.fingers.len() > 1 && self.held && !self.selecting {
            self.held = false;
            out.push(Out::Up(Button::Left));
        }
        out
    }

    pub fn motion(&mut self, id: u32, x: f32, y: f32, t: u32) -> Vec<Out> {
        let moved = self.travel(id, x, y, t);
        let mut out = Vec::new();
        if matches!(moved, Some(Out::Move(..))) && self.selecting && !self.held {
            self.held = true;
            out.push(Out::Down(Button::Left));
        }
        out.extend(moved);
        out
    }

    fn travel(&mut self, id: u32, x: f32, y: f32, t: u32) -> Option<Out> {
        let count = self.fingers.len();
        let slop = SLOP * self.scale;
        let f = self.fingers.iter_mut().find(|f| f.id == id)?;
        let (dx, dy) = (x - f.x, y - f.y);
        let dt = t.wrapping_sub(f.t).clamp(4, 50) as f32;
        if !self.moved {
            if (x - f.x0).hypot(y - f.y0) < slop {
                return None; // f.x stays put, so no motion is lost once the slop is passed
            }
            self.moved = true;
            // Start from here, not from the touch-down point, to avoid a jump.
            (f.x, f.y, f.sx, f.sy, f.t) = (x, y, x, y, t);
            return None;
        }
        (f.x, f.y, f.t) = (x, y, t);

        match (self.most_fingers, count) {
            (1, 1) => {
                f.pace += (dx.hypot(dy) / self.scale / dt - f.pace) * 0.4;
                // The slower the finger, the more smoothing: steady when aiming, no lag when not.
                let follow = (0.35 + f.pace * 1.3).min(1.0);
                let (mx, my) = ((x - f.sx) * follow, (y - f.sy) * follow);
                f.sx += mx;
                f.sy += my;
                let gain = self.feel.gain(f.pace);
                self.rest.0 += mx * gain;
                self.rest.1 += my * gain;
                let (mx, my) = (self.rest.0.trunc(), self.rest.1.trunc());
                self.rest.0 -= mx;
                self.rest.1 -= my;
                self.recent.retain(|(at, ..)| t.wrapping_sub(*at) <= REST_MS + LIFT_MS);
                (mx != 0.0 || my != 0.0).then(|| {
                    self.recent.push((t, mx as i32, my as i32));
                    Out::Move(mx as i32, my as i32)
                })
            }
            (2, 2) => {
                // Each finger reports separately, so each contributes half. The content
                // follows the fingers, at 1.6x since the pad is smaller than the screen.
                let way = if self.feel.scroll_reversed { -1.0 } else { 1.0 };
                let k = way * self.feel.scroll * 1.6 * 120.0 / (100.0 * self.scale) / 2.0;
                self.rest.0 -= dx * k;
                self.rest.1 += dy * k;
                let step = |r: &mut f32| {
                    if r.abs() < WHEEL_STEP {
                        return 0;
                    }
                    let whole = r.trunc();
                    *r -= whole;
                    whole as i32
                };
                let horizontal = step(&mut self.rest.0);
                let vertical = step(&mut self.rest.1);
                (vertical != 0 || horizontal != 0).then_some(Out::Scroll { vertical, horizontal })
            }
            // Three fingers, or the tail of a scroll after one finger lifted.
            _ => None,
        }
    }

    pub fn up(&mut self, id: u32, t: u32) -> Vec<Out> {
        let before = self.fingers.len();
        self.fingers.retain(|f| f.id != id);
        if self.fingers.len() == before || !self.fingers.is_empty() {
            return Vec::new();
        }
        let tapped = self.feel.tap_click && !self.moved && t.wrapping_sub(self.started) <= TAP_MS;
        let mut out = self.take_back(t);
        if self.selecting && self.held {
            // Lifting after a slide keeps selecting; a tap finishes the selection.
            out.extend(if tapped { self.let_go() } else { Vec::new() });
            return out;
        }
        out.extend(match (tapped, self.most_fingers) {
            (true, 1) if !self.feel.tap_drag => {
                vec![Out::Down(Button::Left), Out::Up(Button::Left)]
            }
            (true, 1) => {
                self.release_at = Some(t.wrapping_add(TAP_HOLD_MS));
                if self.held {
                    // Second tap in a row: finish the first click and start another.
                    return vec![Out::Up(Button::Left), Out::Down(Button::Left)];
                }
                self.held = true;
                vec![Out::Down(Button::Left)]
            }
            (true, 2) => vec![Out::Down(Button::Right), Out::Up(Button::Right)],
            _ => self.let_go(),
        });
        out
    }

    /// Undoes the slip of a finger that was resting and then lifted off.
    fn take_back(&mut self, t: u32) -> Vec<Out> {
        let age = |at: u32| t.wrapping_sub(at);
        let recent = std::mem::take(&mut self.recent);
        let sum = |from: u32, to: u32| {
            recent.iter().filter(|(at, ..)| (from..to).contains(&age(*at))).fold((0, 0), |(x, y), m| (x + m.1, y + m.2))
        };
        let far = |(x, y): (i32, i32)| (x as f32).hypot(y as f32) / self.scale;
        let slip = sum(0, LIFT_MS);
        let rested = age(self.started) > REST_MS && far(sum(LIFT_MS, REST_MS)) < 2.0;
        if slip != (0, 0) && rested && far(slip) <= LIFT_MAX { vec![Out::Move(-slip.0, -slip.1)] } else { Vec::new() }
    }

    /// Finishes a tap whose finger did not come back.
    pub fn tick(&mut self, now: u32) -> Vec<Out> {
        match self.release_at {
            Some(at) if now.wrapping_sub(at) as i32 >= 0 => self.let_go(),
            _ => Vec::new(),
        }
    }

    pub fn set_selecting(&mut self, on: bool) -> Vec<Out> {
        self.selecting = on;
        if on { Vec::new() } else { self.let_go() }
    }

    pub fn cancel(&mut self) -> Vec<Out> {
        self.fingers.clear();
        self.let_go()
    }

    fn let_go(&mut self) -> Vec<Out> {
        self.release_at = None;
        if std::mem::take(&mut self.held) { vec![Out::Up(Button::Left)] } else { Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;

    fn pad() -> Trackpad {
        Trackpad::new(1.0, Feel::default())
    }

    /// Slides sideways in steps of `step` pixels every 8 ms and returns how far the pointer went.
    fn stroke(p: &mut Trackpad, step: f32, steps: u32) -> i32 {
        p.down(1, 0.0, 0.0, 0);
        let mut total = 0;
        for i in 1..=steps {
            for out in p.motion(1, i as f32 * step, 0.0, i * 8) {
                if let Out::Move(x, _) = out {
                    total += x;
                }
            }
        }
        p.up(1, steps * 8 + 1000);
        total
    }

    #[test]
    fn tap_clicks_after_a_short_hold() {
        let mut p = pad();
        assert!(p.down(1, 50.0, 50.0, 1000).is_empty());
        assert_eq!(p.up(1, 1080), [Out::Down(Left)]);
        assert!(p.tick(1100).is_empty());
        assert_eq!(p.tick(1080 + TAP_HOLD_MS), [Out::Up(Left)]);
        assert!(!p.pending());
    }

    #[test]
    fn two_taps_make_a_double_click() {
        let mut p = pad();
        p.down(1, 50.0, 50.0, 1000);
        let mut all = p.up(1, 1060);
        all.extend(p.down(2, 50.0, 50.0, 1150));
        all.extend(p.up(2, 1210));
        all.extend(p.tick(1500));
        assert_eq!(all, [Out::Down(Left), Out::Up(Left), Out::Down(Left), Out::Up(Left)]);
    }

    #[test]
    fn tap_then_drag_keeps_the_button_down() {
        let mut p = pad();
        p.down(1, 50.0, 50.0, 1000);
        assert_eq!(p.up(1, 1060), [Out::Down(Left)]);
        assert!(p.down(2, 50.0, 50.0, 1150).is_empty());
        assert!(p.tick(5000).is_empty(), "no release while the finger is down");
        p.motion(2, 70.0, 50.0, 1200);
        assert!(matches!(p.motion(2, 90.0, 50.0, 1210)[..], [Out::Move(..)]));
        assert_eq!(p.up(2, 2000), [Out::Up(Left)]);
    }

    #[test]
    fn moving_does_not_click() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        p.motion(1, 20.0, 0.0, 1010);
        assert!(matches!(p.motion(1, 40.0, 0.0, 1020)[..], [Out::Move(x, 0)] if x >= 10));
        assert!(p.up(1, 1050).is_empty());
    }

    #[test]
    fn jitter_during_a_tap_is_ignored() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        assert!(p.motion(1, 4.0, 3.0, 1010).is_empty());
        assert_eq!(p.up(1, 1050), [Out::Down(Left)]);
    }

    #[test]
    fn slow_is_precise_and_fast_is_quick() {
        let slow = stroke(&mut pad(), 1.0, 200); // 200 px in 1.6 s
        let quick = stroke(&mut pad(), 20.0, 10); // 200 px in 80 ms
        assert!((60..120).contains(&slow), "aiming: {slow}");
        assert!(quick > slow * 2 - 60 && quick < 420, "a flick: {quick}");
    }

    #[test]
    fn speed_and_acceleration_follow_the_settings() {
        let with = |speed, accelerate| {
            let mut p = Trackpad::new(1.0, Feel { speed, accelerate, ..Feel::default() });
            stroke(&mut p, 20.0, 10)
        };
        assert!(with(1.5, true) > with(0.75, true) * 18 / 10);
        assert!(with(0.75, false) < with(0.75, true));
    }

    #[test]
    fn a_shaky_resting_finger_holds_still() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 0);
        p.motion(1, 20.0, 0.0, 10);
        p.motion(1, 22.0, 0.0, 20);
        let mut worst = 0;
        let mut at = 0;
        for i in 0..100u32 {
            let x = 22.0 + if i % 2 == 0 { 0.8 } else { -0.8 };
            for out in p.motion(1, x, 0.0, 30 + i * 8) {
                if let Out::Move(x, _) = out {
                    at += x;
                    worst = worst.max(at.abs());
                }
            }
        }
        assert!(worst <= 2, "wandered {worst} px");
    }

    #[test]
    fn lifting_off_does_not_move_the_target() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 0);
        for i in 1..=20 {
            p.motion(1, i as f32 * 4.0, 0.0, i * 8);
        }
        for i in 0..30 {
            p.motion(1, 80.0, 0.0, 170 + i * 8); // resting on the target
        }
        let mut slip = 0;
        for i in 1..=4 {
            for out in p.motion(1, 80.0, i as f32 * 3.0, 402 + i * 8) {
                if let Out::Move(0, y) = out {
                    slip += y;
                }
            }
        }
        assert!(slip > 0);
        assert_eq!(p.up(1, 440), [Out::Move(0, -slip)]);
    }

    #[test]
    fn a_flick_is_not_taken_back() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 0);
        for i in 1..=20 {
            p.motion(1, i as f32 * 10.0, 0.0, i * 8);
        }
        assert!(p.up(1, 162).is_empty());
    }

    #[test]
    fn taps_can_be_turned_off() {
        let mut p = Trackpad::new(1.0, Feel { tap_click: false, ..Feel::default() });
        p.down(1, 0.0, 0.0, 1000);
        assert!(p.up(1, 1050).is_empty());
        let mut p = Trackpad::new(1.0, Feel { tap_drag: false, ..Feel::default() });
        p.down(1, 0.0, 0.0, 1000);
        assert_eq!(p.up(1, 1050), [Out::Down(Left), Out::Up(Left)]);
        assert!(!p.pending());
    }

    #[test]
    fn two_fingers_scroll_and_never_move_the_pointer() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        p.down(2, 50.0, 0.0, 1005);
        let mut scrolled = 0;
        for i in 1..=10 {
            for id in [1, 2] {
                let x = if id == 1 { 0.0 } else { 50.0 };
                match p.motion(id, x, i as f32 * 12.0, 1010 + i * 8)[..] {
                    [Out::Scroll { vertical, horizontal: 0 }] => scrolled += vertical,
                    [] => {}
                    ref other => panic!("unexpected {other:?}"),
                }
            }
        }
        assert!(scrolled > 100, "dragging down scrolls up (positive wheel): {scrolled}");
        assert!(p.up(1, 1200).is_empty());
        assert!(p.motion(2, 90.0, 200.0, 1210).is_empty(), "leftover finger is inert");
        assert!(p.up(2, 1220).is_empty());
    }

    #[test]
    fn two_finger_tap_right_clicks() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        p.down(2, 50.0, 0.0, 1010);
        assert!(p.up(1, 1080).is_empty());
        assert_eq!(p.up(2, 1090), [Out::Down(Right), Out::Up(Right)]);
    }

    #[test]
    fn select_mode_drags_across_finger_lifts() {
        let mut p = pad();
        p.set_selecting(true);
        p.down(1, 0.0, 0.0, 1000);
        p.motion(1, 20.0, 0.0, 1010);
        assert!(matches!(p.motion(1, 40.0, 0.0, 1020)[..], [Out::Down(Left), Out::Move(..)]));
        assert!(p.up(1, 1300).is_empty(), "lifting must not end the selection");
        p.down(2, 0.0, 0.0, 2000);
        p.motion(2, 20.0, 0.0, 2010);
        assert!(matches!(p.motion(2, 40.0, 0.0, 2020)[..], [Out::Move(..)]));
        p.up(2, 2400);
        assert_eq!(p.set_selecting(false), [Out::Up(Left)]);
    }

    #[test]
    fn tap_in_select_mode_places_the_caret_then_finishes() {
        let mut p = pad();
        p.set_selecting(true);
        p.down(1, 0.0, 0.0, 1000);
        assert_eq!(p.up(1, 1050), [Out::Down(Left)]);
        assert_eq!(p.tick(1050 + TAP_HOLD_MS), [Out::Up(Left)]);
    }

    #[test]
    fn cancel_never_leaves_the_button_stuck() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        p.up(1, 1050);
        p.down(1, 0.0, 0.0, 1100);
        assert_eq!(p.cancel(), [Out::Up(Left)]);
        assert!(!p.pending());
    }
}
