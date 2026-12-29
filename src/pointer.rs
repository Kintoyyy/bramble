//! Keeps the mouse pointer off the keyboard, where it would only be in the way.
//!
//! It stops at the edge. Pushing on against the edge takes it across, so that the taskbar
//! below a docked keyboard stays within reach.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    fn clamp(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x.clamp(self.left, self.right - 1), y.clamp(self.top, self.bottom - 1))
    }
}

#[derive(Default)]
pub struct Fence {
    /// How far the finger has pushed against the edge.
    pushed: i32,
}

impl Fence {
    /// Where a movement of `by` ends. `across` is how far to push to get to the other side.
    pub fn step(&mut self, from: (i32, i32), by: (i32, i32), screen: Area, keyboard: Area, across: i32) -> (i32, i32) {
        let to = screen.clamp((from.0 + by.0, from.1 + by.1));
        if !keyboard.contains(to) || keyboard.contains(from) {
            self.pushed = 0;
            return to;
        }
        let upright = from.1 < keyboard.top || from.1 >= keyboard.bottom;
        let (at, way, near, far) = if upright {
            (from.1, by.1, keyboard.top - 1, keyboard.bottom)
        } else {
            (from.0, by.0, keyboard.left - 1, keyboard.right)
        };
        self.pushed += way;
        let (side, other) = if at <= near { (near, far) } else { (far, near) };
        let place = |v: i32| if upright { (to.0, v) } else { (v, to.1) };
        let through = self.pushed.abs() > across && screen.contains(place(other));
        if through {
            self.pushed = 0;
        }
        place(if through { other } else { side })
    }

    /// Where the pointer should start from if it is on the keyboard now: last time's place, or
    /// the middle of the free part of the screen.
    pub fn start(&mut self, at: (i32, i32), last: Option<(i32, i32)>, screen: Area, keyboard: Area) -> (i32, i32) {
        self.pushed = 0;
        if !keyboard.contains(at) {
            return at;
        }
        let free = |p: &(i32, i32)| screen.contains(*p) && !keyboard.contains(*p);
        let above = keyboard.top - screen.top >= screen.bottom - keyboard.bottom;
        let y = if above { (screen.top + keyboard.top) / 2 } else { (keyboard.bottom + screen.bottom) / 2 };
        last.filter(free).unwrap_or(((screen.left + screen.right) / 2, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0, top: 0, right: 1600, bottom: 2560 };
    const DOCKED: Area = Area { left: 0, top: 1990, right: 1600, bottom: 2500 };
    const FLOATING: Area = Area { left: 400, top: 1000, right: 1200, bottom: 1600 };

    #[test]
    fn stops_at_the_keyboard_and_slides_along_it() {
        let mut f = Fence::default();
        assert_eq!(f.step((800, 1985), (30, 20), SCREEN, DOCKED, 80), (830, 1989));
        assert_eq!(f.step((830, 1989), (30, 20), SCREEN, DOCKED, 80), (860, 1989));
        assert_eq!(f.step((860, 1989), (0, -20), SCREEN, DOCKED, 80), (860, 1969));
    }

    #[test]
    fn pushing_on_crosses_to_the_taskbar_and_back() {
        let mut f = Fence::default();
        let mut at = (800, 1980);
        for _ in 0..12 {
            at = f.step(at, (0, 10), SCREEN, DOCKED, 80);
        }
        assert!(at.1 >= 2500, "{at:?}");
        for _ in 0..12 {
            at = f.step(at, (0, -10), SCREEN, DOCKED, 80);
        }
        assert!(at.1 < 1990, "{at:?}");
    }

    #[test]
    fn goes_around_a_floating_keyboard() {
        let mut f = Fence::default();
        assert_eq!(f.step((390, 1200), (30, 4), SCREEN, FLOATING, 80), (399, 1204));
        assert_eq!(f.step((1210, 1200), (-30, 0), SCREEN, FLOATING, 80), (1200, 1200));
        assert_eq!(f.step((390, 1200), (900, 0), SCREEN, FLOATING, 80).1, 1200);
    }

    #[test]
    fn never_starts_on_the_keyboard() {
        let mut f = Fence::default();
        assert_eq!(f.start((800, 2200), None, SCREEN, DOCKED), (800, 995));
        assert_eq!(f.start((800, 2200), Some((100, 300)), SCREEN, DOCKED), (100, 300));
        assert_eq!(f.start((800, 2200), Some((100, 2100)), SCREEN, DOCKED), (800, 995));
        assert_eq!(f.start((70, 80), Some((100, 300)), SCREEN, DOCKED), (70, 80));
    }
}
