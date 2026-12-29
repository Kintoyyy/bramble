//! Turns finger contacts on the trackpad into mouse output.
//!
//! One finger moves, tap clicks, tap-then-drag drags, two fingers scroll, two fingers sideways
//! go back and forward. In select mode the first slide presses the left button and keeps it down
//! across finger lifts, so long selections do not need a long pad. Everything else is a `Gesture`,
//! and the settings say what that does.
//!
//! Three things keep the pointer precise: slow movement is scaled down, shaky contacts are
//! smoothed, and the little jump a finger makes while lifting off is taken back.

use crate::gestures::Gesture;
use crate::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Move(i32, i32),
    /// Wheel units (120 = one notch), already in Windows' sign convention.
    Scroll { vertical: i32, horizontal: i32 },
    Down(Button),
    Up(Button),
    /// To the previous or next page, as with the side buttons of a mouse.
    Back,
    Forward,
    Gesture(Gesture),
}

/// What two fingers moving sideways do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Swipe {
    Scroll,
    #[default]
    LeftIsBack,
    RightIsBack,
}

const TAP_MS: u32 = 220;
/// Fingers that rest this long and lift without having moved mean something by it. If they move
/// after all, they just took a moment to find the pointer.
pub const HOLD_MS: u32 = 480;
/// But not if they were forgotten there.
const FORGOTTEN_MS: u32 = 4000;
/// Size of the corners of the trackpad.
const CORNER: f32 = 48.0;
/// After a tap the button stays down this long, so a finger coming back can drag.
pub const TAP_HOLD_MS: u32 = 170;
const SLOP: f32 = 9.0;
/// Smallest wheel step sent; keeps scrolling smooth without flooding apps.
const WHEEL_STEP: f32 = 5.0;
/// How long a flick rolls on, more or less.
const ROLL_MS: f32 = 380.0;
/// In wheel units per millisecond: slower than this it stops, and faster it never gets.
const ROLL_MIN: f32 = 0.06;
const ROLL_MAX: f32 = 24.0;
/// Movement this shortly before lifting is a rolling fingertip, not a wish, if the finger
/// was resting before that.
const LIFT_MS: u32 = 60;
const LIFT_MAX: f32 = 14.0;
const REST_MS: u32 = 160;
/// Two fingers have to go this far before it is clear whether they mean up or sideways.
const DECIDE: f32 = 10.0;
/// And this far sideways to turn a page.
const TURN: f32 = 56.0;

/// Wheel units for every step of the thumb on the scroll strip, which is short.
const STRIP_GAIN: f32 = 2.8;
/// Speed of an arrow that is held, in wheel units per millisecond: at first, and at most.
const GLIDE: f32 = 0.9;
const GLIDE_MAX: f32 = 5.0;
/// How long it takes to get faster.
const GLIDE_MS: f32 = 1100.0;

/// How the trackpad behaves; from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// Pointer pixels per finger pixel at a normal pace.
    pub speed: f32,
    /// How much faster a fast finger is; 0 is not at all, 1 is normal.
    pub accelerate: f32,
    pub tap_click: bool,
    pub tap_drag: bool,
    pub scroll: f32,
    /// How far a flick rolls on; 0 is not at all, 1 is normal.
    pub momentum: f32,
    pub scroll_reversed: bool,
    pub swipe: Swipe,
    /// Whether the left and the right corner at the top have something of their own to do.
    pub corners: [bool; 2],
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            speed: 0.75,
            accelerate: 1.0,
            tap_click: true,
            tap_drag: true,
            scroll: 1.0,
            momentum: 1.0,
            scroll_reversed: false,
            swipe: Swipe::default(),
            corners: [false; 2],
        }
    }
}

impl Feel {
    /// `pace` is in 96-DPI units per millisecond; a relaxed stroke is around 0.4.
    fn gain(&self, pace: f32) -> f32 {
        // Below a relaxed pace someone is aiming: down to half speed.
        let careful = 0.5 + 0.5 * (pace / 0.25).min(1.0);
        let hurry = ((pace - 0.5) / 2.0).clamp(0.0, 1.0);
        self.speed * careful * (1.0 + 1.6 * hurry * self.accelerate)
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

/// Scrolling that goes on after a flick, or while an arrow is held.
#[derive(Clone, Copy, Debug)]
struct Roll {
    speed: (f32, f32),
    rest: (f32, f32),
    last: f64,
    held: bool,
}

/// The thumb on the scroll strip.
#[derive(Clone, Copy, Debug)]
struct Thumb {
    y0: f32,
    y: f32,
    t: u32,
    moved: bool,
    pace: f32,
    rest: f32,
    /// Speed of the wheel, and what was left of the flick before.
    wheel: f32,
    carried: f32,
}

/// Takes the whole wheel steps out of `rest`.
fn step(rest: &mut f32) -> i32 {
    if rest.abs() < WHEEL_STEP {
        return 0;
    }
    let whole = rest.trunc();
    *rest -= whole;
    whole as i32
}

/// Where two fingers are going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Course {
    #[default]
    Unclear,
    Upright,
    Sideways,
    /// The page was turned; one per swipe.
    Turned,
}

#[derive(Default)]
pub struct Trackpad {
    pub scale: f32,
    pub feel: Feel,
    /// Where it is, in the same coordinates as the fingers.
    pub area: Rect,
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
    course: Course,
    /// Speed of the wheel while scrolling, in units per millisecond: sideways and upright.
    wheel: (f32, f32),
    wheeled_at: u32,
    /// What was left of the last flick when the fingers came back.
    carried: (f32, f32),
    roll: Option<Roll>,
    /// How far two fingers have gone.
    gone: (f32, f32),
    selecting: bool,
    thumb: Option<Thumb>,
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

    /// Whether `roll` has to be called for every frame.
    pub fn rolling(&self) -> bool {
        self.roll.is_some()
    }

    pub fn stop_rolling(&mut self) {
        self.roll = None;
    }

    /// Goes on scrolling after a flick. `now` is in milliseconds and only compared to itself.
    pub fn roll(&mut self, now: f64) -> Option<Out> {
        let r = self.roll.as_mut()?;
        let ms = if r.last < 0.0 { 8.0 } else { (now - r.last).clamp(0.0, 40.0) as f32 };
        r.last = now;
        r.rest.0 += r.speed.0 * ms;
        r.rest.1 += r.speed.1 * ms;
        // Held, it gets faster and faster instead.
        let change = if r.held { (ms / GLIDE_MS).exp() } else { (-ms / (ROLL_MS * self.feel.momentum)).exp() };
        r.speed = (r.speed.0 * change, r.speed.1 * change);
        if r.held {
            r.speed.1 = r.speed.1.clamp(-GLIDE_MAX, GLIDE_MAX);
        }
        let (horizontal, vertical) = (step(&mut r.rest.0), step(&mut r.rest.1));
        if r.speed.0.hypot(r.speed.1) < ROLL_MIN {
            self.roll = None;
        }
        (vertical != 0 || horizontal != 0).then_some(Out::Scroll { vertical, horizontal })
    }

    pub fn down(&mut self, id: u32, x: f32, y: f32, t: u32) -> Vec<Out> {
        let mut out = Vec::new();
        // A finger stops the roll. If it swipes again the same way, that adds up.
        if self.fingers.is_empty() {
            let speed = self.roll.take().map_or((0.0, 0.0), |r| r.speed);
            self.carried = speed;
            self.wheel = (0.0, 0.0);
        }
        if self.fingers.is_empty() {
            self.started = t;
            self.most_fingers = 0;
            self.moved = false;
            self.rest = (0.0, 0.0);
            self.course = Course::Unclear;
            self.gone = (0.0, 0.0);
            self.recent.clear();
            self.release_at = None; // a finger is back: keep holding, this may be a drag
        }
        self.fingers.push(Finger { id, x, y, x0: x, y0: y, t, sx: x, sy: y, pace: 0.0 });
        self.most_fingers = self.most_fingers.max(self.fingers.len());
        if self.fingers.len() == 3 && self.course != Course::Turned {
            // Whatever two of them began does not count.
            self.course = Course::Unclear;
            self.gone = (0.0, 0.0);
        }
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
                f.pace += (dx.hypot(dy) / self.scale / dt - f.pace) * 0.4;
                // Fast fingers want to get somewhere far away.
                let hurry = 1.0 + 1.5 * ((f.pace - 0.6) / 2.4).clamp(0.0, 1.0);
                let upright = self.feel.swipe != Swipe::Scroll;
                if upright && let Some(turn) = self.swipe(dx / 2.0, dy / 2.0) {
                    return turn;
                }
                // Each finger reports separately, so each contributes half. The content
                // follows the fingers, at 1.6x since the pad is smaller than the screen.
                let way = if self.feel.scroll_reversed { -1.0 } else { 1.0 };
                let k = way * hurry * self.feel.scroll * 1.6 * 120.0 / (100.0 * self.scale) / 2.0;
                let by = (if upright { 0.0 } else { -dx * k }, dy * k);
                self.rest.0 += by.0;
                self.rest.1 += by.1;
                // Both fingers together; coming to rest counts more than picking up.
                let now = (by.0 * 2.0 / dt, by.1 * 2.0 / dt);
                let same_way = now.0 * self.wheel.0 + now.1 * self.wheel.1 >= 0.0;
                let ease = if same_way { 0.22 } else { 0.6 };
                self.wheel.0 += (now.0 - self.wheel.0) * ease;
                self.wheel.1 += (now.1 - self.wheel.1) * ease;
                self.wheeled_at = t;
                let horizontal = step(&mut self.rest.0);
                let vertical = step(&mut self.rest.1);
                (vertical != 0 || horizontal != 0).then_some(Out::Scroll { vertical, horizontal })
            }
            (3, 3) => self.three(dx / 3.0, dy / 3.0),
            // The tail of a scroll after one finger lifted, or a whole hand.
            _ => None,
        }
    }

    /// Decides between scrolling and turning a page. None means this is for scrolling.
    fn swipe(&mut self, dx: f32, dy: f32) -> Option<Option<Out>> {
        self.gone.0 += dx / self.scale;
        self.gone.1 += dy / self.scale;
        let (x, y) = self.gone;
        if self.course == Course::Unclear {
            if x.hypot(y) < DECIDE {
                return Some(None);
            }
            self.course = if x.abs() > y.abs() * 1.4 { Course::Sideways } else { Course::Upright };
        }
        match self.course {
            Course::Upright => None,
            Course::Sideways if x.abs() >= TURN => {
                self.course = Course::Turned;
                let back = (x < 0.0) == (self.feel.swipe == Swipe::LeftIsBack);
                Some(Some(if back { Out::Back } else { Out::Forward }))
            }
            _ => Some(None),
        }
    }

    /// Three fingers mean one thing per swipe.
    fn three(&mut self, dx: f32, dy: f32) -> Option<Out> {
        self.gone.0 += dx / self.scale;
        self.gone.1 += dy / self.scale;
        let (x, y) = self.gone;
        if self.course == Course::Turned || x.hypot(y) < TURN {
            return None;
        }
        self.course = Course::Turned;
        Some(Out::Gesture(match () {
            _ if x.abs() > y.abs() && x < 0.0 => Gesture::ThreeLeft,
            _ if x.abs() > y.abs() => Gesture::ThreeRight,
            _ if y < 0.0 => Gesture::ThreeUp,
            _ => Gesture::ThreeDown,
        }))
    }

    /// The corner a tap was in, if that has something of its own to do.
    fn corner(&self, x: f32, y: f32) -> Option<Gesture> {
        let (a, [left, right]) = (self.area, self.feel.corners);
        let size = (CORNER * self.scale).min(a.w * 0.3).min(a.h * 0.4);
        match () {
            _ if y >= a.y + size => None,
            _ if left && x < a.x + size => Some(Gesture::LeftCorner),
            _ if right && x >= a.right() - size => Some(Gesture::RightCorner),
            _ => None,
        }
    }

    /// What fingers mean that lift without having moved, other than a click.
    fn rested(&self, last: Finger, lasted: u32) -> Option<Gesture> {
        if self.moved || self.held || self.selecting {
            return None;
        }
        match self.most_fingers {
            1 if lasted <= TAP_MS => self.corner(last.x0, last.y0),
            2 if lasted <= TAP_MS => self.feel.tap_click.then_some(Gesture::TwoTap),
            3 if lasted <= TAP_MS => self.feel.tap_click.then_some(Gesture::ThreeTap),
            // A finger that stopped the scrolling may rest while someone reads.
            _ if !(HOLD_MS..FORGOTTEN_MS).contains(&lasted) || self.carried != (0.0, 0.0) => None,
            1 => Some(Gesture::Hold),
            2 => Some(Gesture::TwoHold),
            _ => None,
        }
    }

    pub fn up(&mut self, id: u32, t: u32) -> Vec<Out> {
        let before = self.fingers.len();
        let Some(at) = self.fingers.iter().position(|f| f.id == id) else { return Vec::new() };
        let last = self.fingers.remove(at);
        if before == 2 && self.fingers.len() == 1 && self.most_fingers == 2 {
            self.let_roll(t);
        }
        if !self.fingers.is_empty() {
            return Vec::new();
        }
        let lasted = t.wrapping_sub(self.started);
        if let Some(gesture) = self.rested(last, lasted) {
            return vec![Out::Gesture(gesture)];
        }
        let tapped = self.feel.tap_click && !self.moved && lasted <= TAP_MS;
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
            _ => self.let_go(),
        });
        out
    }

    /// The first of two fingers lifted: was that a flick?
    fn let_roll(&mut self, t: u32) {
        let before = std::mem::take(&mut self.carried);
        if self.feel.momentum <= 0.0 || t.wrapping_sub(self.wheeled_at) > 50 || !self.moved {
            return;
        }
        self.flick(self.wheel, before, self.rest);
    }

    /// Lets the wheel go at this speed. `before` is what was left of the flick before.
    fn flick(&mut self, wheel: (f32, f32), before: (f32, f32), rest: (f32, f32)) {
        let along = before.0 * wheel.0 + before.1 * wheel.1 > 0.0;
        let carry = if along { 0.7 } else { 0.0 };
        let mut speed = (wheel.0 + before.0 * carry, wheel.1 + before.1 * carry);
        let fast = speed.0.hypot(speed.1);
        if fast > ROLL_MAX {
            speed = (speed.0 * ROLL_MAX / fast, speed.1 * ROLL_MAX / fast);
        }
        // Someone who scrolls slowly wants to stay close to where they let go.
        let ease = ((fast - 0.3) / 0.9).clamp(0.0, 1.0);
        speed = (speed.0 * ease, speed.1 * ease);
        if fast * ease > ROLL_MIN {
            self.roll = Some(Roll { speed, rest, last: -1.0, held: false });
        }
    }

    // ---- scroll strip ----------------------------------------------------

    /// A thumb lands on the strip, which works like a scroll bar: down is down.
    pub fn strip_down(&mut self, y: f32, t: u32) {
        let carried = self.roll.take().map_or(0.0, |r| r.speed.1);
        self.thumb = Some(Thumb { y0: y, y, t, moved: false, pace: 0.0, rest: 0.0, wheel: 0.0, carried });
    }

    pub fn strip_motion(&mut self, y: f32, t: u32) -> Option<Out> {
        let thumb = self.thumb.as_mut()?;
        if !thumb.moved {
            if (y - thumb.y0).abs() >= SLOP * 0.6 * self.scale {
                (thumb.moved, thumb.y, thumb.t) = (true, y, t);
            }
            return None;
        }
        let dt = t.wrapping_sub(thumb.t).clamp(4, 50) as f32;
        let dy = (y - thumb.y) / self.scale;
        (thumb.y, thumb.t) = (y, t);
        thumb.pace += (dy.abs() / dt - thumb.pace) * 0.4;
        let hurry = 1.0 + 1.5 * ((thumb.pace - 0.5) / 2.0).clamp(0.0, 1.0);
        let by = -dy * hurry * self.feel.scroll * STRIP_GAIN;
        thumb.rest += by;
        let now = by / dt;
        thumb.wheel += (now - thumb.wheel) * if now * thumb.wheel >= 0.0 { 0.35 } else { 0.7 };
        let vertical = step(&mut thumb.rest);
        (vertical != 0).then_some(Out::Scroll { vertical, horizontal: 0 })
    }

    pub fn strip_up(&mut self, t: u32) {
        let Some(thumb) = self.thumb.take() else { return };
        if self.feel.momentum > 0.0 && thumb.moved && t.wrapping_sub(thumb.t) <= 50 {
            self.flick((0.0, thumb.wheel), (0.0, thumb.carried), (0.0, thumb.rest));
        }
    }

    /// One notch for a tap on an arrow.
    pub fn notch(&mut self, up: bool) -> Out {
        self.roll = None;
        Out::Scroll { vertical: if up { 120 } else { -120 }, horizontal: 0 }
    }

    /// The arrow is still held: goes on until `strip_up` or `stop_rolling`.
    pub fn glide(&mut self, up: bool) {
        let speed = GLIDE * self.feel.scroll.max(0.4);
        self.roll = Some(Roll { speed: (0.0, if up { speed } else { -speed }), rest: (0.0, 0.0), last: -1.0, held: true });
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
        self.roll = None;
        self.thumb = None;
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

    /// Wheel units while a thumb slides along the strip, and after it has let go.
    fn slide(p: &mut Trackpad, step: f32, steps: u32, wait: u32) -> (i32, i32) {
        let units = |o: Option<Out>| if let Some(Out::Scroll { vertical, horizontal: 0 }) = o { vertical } else { 0 };
        p.strip_down(300.0, 1000);
        let during = (1..=steps).map(|i| units(p.strip_motion(300.0 + i as f32 * step, 1000 + i * 8))).sum();
        p.strip_up(1000 + steps * 8 + wait);
        let mut after = 0;
        for i in 0..2000 {
            after += units(p.roll(i as f64 * 8.0));
        }
        assert!(!p.rolling());
        (during, after)
    }

    #[test]
    fn the_strip_works_like_a_scroll_bar() {
        let (during, after) = slide(&mut pad(), 0.8, 90, 0);
        assert!(during < -100, "down is down: {during}");
        assert_eq!(after, 0, "slowly, it stays where it is let go");
        let (during, after) = slide(&mut pad(), -14.0, 14, 0);
        assert!(during > 400 && after > 400, "a flick rolls on: {during} {after}");
        assert_eq!(slide(&mut pad(), -14.0, 14, 200).1, 0, "but not after a rest");
        assert_eq!(slide(&mut pad(), 0.5, 6, 0), (0, 0), "a tap does nothing");
        let mut calm = Trackpad::new(1.0, Feel { momentum: 0.0, ..Feel::default() });
        assert_eq!(slide(&mut calm, -14.0, 14, 0).1, 0);
    }

    #[test]
    fn a_held_arrow_goes_on_until_it_is_let_go() {
        let mut p = pad();
        assert_eq!(p.notch(false), Out::Scroll { vertical: -120, horizontal: 0 });
        p.glide(false);
        let far = |p: &mut Trackpad, from: u32| -> i32 {
            (from..from + 125).filter_map(|i| p.roll(i as f64 * 8.0)).map(|o| if let Out::Scroll { vertical, .. } = o { vertical } else { 0 }).sum()
        };
        let (first, third) = (far(&mut p, 0), { far(&mut p, 125); far(&mut p, 250) });
        assert!(first < -600 && third < first * 2, "faster with time: {first} {third}");
        assert!(third > -5100 && p.rolling());
        p.stop_rolling();
        assert_eq!(p.roll(9000.0), None);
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
        assert!(with(1.5, 1.0) > with(0.75, 1.0) * 18 / 10);
        assert!(with(0.75, 0.0) < with(0.75, 1.0) && with(0.75, 1.0) < with(0.75, 2.0));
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

    /// Two fingers going (dx, dy) per step, and what comes of it.
    fn pair(p: &mut Trackpad, dx: f32, dy: f32, steps: u32) -> Vec<Out> {
        p.down(1, 0.0, 0.0, 1000);
        p.down(2, 60.0, 0.0, 1005);
        let mut out = Vec::new();
        for i in 1..=steps {
            for (id, x) in [(1, 0.0), (2, 60.0)] {
                out.extend(p.motion(id, x + i as f32 * dx, i as f32 * dy, 1010 + i * 8));
            }
        }
        p.up(1, 3000);
        p.up(2, 3000);
        out
    }

    #[test]
    fn two_fingers_sideways_turn_one_page() {
        assert_eq!(pair(&mut pad(), -9.0, 1.0, 40), [Out::Back]);
        assert_eq!(pair(&mut pad(), 9.0, -1.0, 40), [Out::Forward]);
        assert_eq!(pair(&mut pad(), 9.0, 0.0, 3), [], "a short slip is nothing");
        let feel = Feel { swipe: Swipe::RightIsBack, ..Feel::default() };
        assert_eq!(pair(&mut Trackpad::new(1.0, feel), 9.0, 0.0, 40), [Out::Back]);
        let feel = Feel { swipe: Swipe::Scroll, ..Feel::default() };
        let wheel = pair(&mut Trackpad::new(1.0, feel), 9.0, 0.0, 40);
        assert!(!wheel.is_empty() && wheel.iter().all(|o| matches!(o, Out::Scroll { vertical: 0, .. })));
    }

    /// Flicks down over `px` pixels per 8 ms, lifts, and lets it roll. Returns what was
    /// scrolled by the fingers and by the roll.
    fn flick(p: &mut Trackpad, px: f32, start: u32) -> (i32, i32) {
        let sum = |outs: Vec<Out>| outs.iter().map(|o| if let Out::Scroll { vertical, .. } = o { *vertical } else { 0 }).sum::<i32>();
        p.down(1, 0.0, 0.0, start);
        p.down(2, 60.0, 0.0, start);
        let mut by_hand = 0;
        for i in 1..=12 {
            for (id, x) in [(1, 0.0), (2, 60.0)] {
                by_hand += sum(p.motion(id, x, i as f32 * px, start + i * 8));
            }
        }
        p.up(1, start + 100);
        p.up(2, start + 104);
        let mut rolled = 0;
        let mut t = 0.0;
        while p.rolling() && t < 300.0 {
            t += 8.0;
            rolled += sum(p.roll(t).into_iter().collect());
        }
        (by_hand, rolled)
    }

    #[test]
    fn a_flick_rolls_on_and_another_one_goes_faster() {
        let mut p = pad();
        let (by_hand, first) = flick(&mut p, 16.0, 1000);
        assert!(first > by_hand / 2, "{by_hand} by hand, {first} rolling");
        let (_, second) = flick(&mut p, 16.0, 1500);
        assert!(second > first * 12 / 10, "{first} then {second}");
        for i in 0..2000 {
            p.roll(1000.0 + i as f64 * 8.0);
        }
        assert!(!p.rolling(), "it has to stop some time");
    }

    #[test]
    fn slow_scrolling_and_no_momentum_do_not_roll() {
        assert_eq!(flick(&mut pad(), 1.2, 1000).1, 0);
        let still = Feel { momentum: 0.0, ..Feel::default() };
        assert_eq!(flick(&mut Trackpad::new(1.0, still), 16.0, 1000).1, 0);
        let mut p = pad();
        flick(&mut p, 16.0, 1000);
        assert!(p.rolling());
        p.down(1, 0.0, 0.0, 1400);
        assert!(!p.rolling(), "a finger stops it");
        p.up(1, 1450);
        assert!(!p.rolling());
    }

    #[test]
    fn faster_fingers_scroll_further() {
        let far = |step: f32, n: u32| {
            let out = pair(&mut pad(), 0.0, step, n);
            out.iter().map(|o| if let Out::Scroll { vertical, .. } = o { *vertical } else { 0 }).sum::<i32>()
        };
        assert!(far(20.0, 10) > far(2.0, 100) * 13 / 10, "{} {}", far(20.0, 10), far(2.0, 100));
    }

    #[test]
    fn scrolling_does_not_turn_pages_or_drift() {
        let out = pair(&mut pad(), 4.0, 9.0, 60);
        assert!(!out.is_empty() && out.iter().all(|o| matches!(o, Out::Scroll { horizontal: 0, .. })), "{out:?}");
    }

    #[test]
    fn two_and_three_fingers_tap() {
        let mut p = pad();
        p.down(1, 0.0, 0.0, 1000);
        p.down(2, 50.0, 0.0, 1010);
        assert!(p.up(1, 1080).is_empty());
        assert_eq!(p.up(2, 1090), [Out::Gesture(Gesture::TwoTap)]);
        for id in 1..=3 {
            p.down(id, id as f32 * 60.0, 0.0, 2000 + id * 10);
        }
        assert_eq!([p.up(1, 2080), p.up(2, 2085), p.up(3, 2090)].concat(), [Out::Gesture(Gesture::ThreeTap)]);
        let mut p = Trackpad::new(1.0, Feel { tap_click: false, ..Feel::default() });
        p.down(1, 0.0, 0.0, 1000);
        p.down(2, 50.0, 0.0, 1010);
        assert_eq!([p.up(1, 1080), p.up(2, 1090)].concat(), []);
    }

    #[test]
    fn resting_fingers_mean_something_only_if_they_never_move() {
        let mut p = pad();
        p.down(1, 50.0, 50.0, 1000);
        p.motion(1, 53.0, 52.0, 1300);
        assert_eq!(p.up(1, 1000 + HOLD_MS), [Out::Gesture(Gesture::Hold)]);
        p.down(1, 50.0, 50.0, 3000);
        assert_eq!(p.up(1, 3400), [], "neither a tap nor a hold");
        p.down(1, 50.0, 50.0, 5000);
        p.motion(1, 80.0, 50.0, 5900);
        assert_eq!(p.up(1, 6200), [], "it only took a while to start");
        p.down(1, 50.0, 50.0, 10_000);
        assert_eq!(p.up(1, 60_000), [], "forgotten there");
        p.down(1, 50.0, 50.0, 70_000);
        p.down(2, 90.0, 50.0, 70_020);
        assert_eq!([p.up(1, 70_600), p.up(2, 70_610)].concat(), [Out::Gesture(Gesture::TwoHold)]);
        // The second half of a tap and drag that did not go anywhere.
        p.down(1, 50.0, 50.0, 80_000);
        p.up(1, 80_060);
        p.down(1, 50.0, 50.0, 80_150);
        assert_eq!(p.up(1, 80_900), [Out::Up(Left)]);
        // Stopping what rolls, to read it.
        flick(&mut p, 16.0, 90_000);
        p.down(1, 0.0, 0.0, 90_400);
        assert_eq!(p.up(1, 91_400), []);
        p.set_selecting(true);
        p.down(1, 0.0, 0.0, 95_000);
        assert_eq!(p.up(1, 95_700), []);
    }

    #[test]
    fn corners_click_until_they_get_something_to_do() {
        let tap = |corners, x, y| {
            let mut p = Trackpad::new(1.0, Feel { corners, ..Feel::default() });
            p.area = Rect::new(1000.0, 60.0, 300.0, 250.0);
            p.down(1, x, y, 1000);
            p.up(1, 1050)[0]
        };
        let click = Out::Down(Left);
        assert_eq!(tap([false; 2], 1005.0, 65.0), click);
        assert_eq!(tap([true, false], 1005.0, 65.0), Out::Gesture(Gesture::LeftCorner));
        assert_eq!(tap([true, false], 1295.0, 65.0), click);
        assert_eq!(tap([false, true], 1295.0, 65.0), Out::Gesture(Gesture::RightCorner));
        assert_eq!(tap([true; 2], 1150.0, 65.0), click, "between them");
        assert_eq!(tap([true; 2], 1005.0, 130.0), click, "below them");
    }

    #[test]
    fn three_fingers_do_one_thing_per_swipe() {
        let swipe = |dx: f32, dy: f32| {
            let mut p = pad();
            let mut out = Vec::new();
            for id in 1..=3 {
                p.down(id, id as f32 * 60.0, 0.0, 1000 + id * 30);
            }
            for i in 1..=30 {
                for id in 1..=3 {
                    out.extend(p.motion(id, id as f32 * 60.0 + i as f32 * dx, i as f32 * dy, 1100 + i * 8));
                }
            }
            for id in 1..=3 {
                out.extend(p.up(id, 1400 + id));
            }
            out
        };
        assert_eq!(swipe(0.0, -9.0), [Out::Gesture(Gesture::ThreeUp)]);
        assert_eq!(swipe(1.0, 9.0), [Out::Gesture(Gesture::ThreeDown)]);
        assert_eq!(swipe(-9.0, 2.0), [Out::Gesture(Gesture::ThreeLeft)]);
        assert_eq!(swipe(9.0, 0.0), [Out::Gesture(Gesture::ThreeRight)]);
        assert_eq!(swipe(0.0, 0.9), [], "a short slip is nothing");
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
