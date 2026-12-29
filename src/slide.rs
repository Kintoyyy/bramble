//! Sliding a finger along the space bar moves the text cursor with arrow keys.

use crate::layout::vk;

const SLOP: f32 = 14.0;
const STEP_X: f32 = 13.0;
/// Lines are easy to overshoot, so they take a longer slide.
const STEP_Y: f32 = 26.0;

pub struct Slide {
    scale: f32,
    x: f32,
    y: f32,
    pub sliding: bool,
}

impl Slide {
    pub fn new(x: f32, y: f32, scale: f32) -> Self {
        Self { scale, x, y, sliding: false }
    }

    /// Arrow keys to tap for this movement.
    pub fn motion(&mut self, x: f32, y: f32) -> Vec<u16> {
        if !self.sliding {
            if (x - self.x).hypot(y - self.y) < SLOP * self.scale {
                return Vec::new();
            }
            self.sliding = true;
            (self.x, self.y) = (x, y);
            return Vec::new();
        }
        let (sx, sy) = (STEP_X * self.scale, STEP_Y * self.scale);
        let nx = ((x - self.x) / sx).trunc();
        let ny = ((y - self.y) / sy).trunc();
        self.x += nx * sx;
        self.y += ny * sy;
        // Mostly sideways movement should not also change lines, and vice versa.
        if ny != 0.0 {
            self.x = x;
        }
        let tap = |n: f32, neg, pos| vec![if n < 0.0 { neg } else { pos }; n.abs() as usize];
        let mut keys = tap(nx, vk::LEFT, vk::RIGHT);
        keys.extend(tap(ny, vk::UP, vk::DOWN));
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_movement_is_still_a_space() {
        let mut s = Slide::new(100.0, 100.0, 1.0);
        assert!(s.motion(108.0, 104.0).is_empty());
        assert!(!s.sliding);
    }

    #[test]
    fn slides_become_arrows_both_ways() {
        let mut s = Slide::new(0.0, 0.0, 1.0);
        s.motion(15.0, 0.0);
        assert!(s.sliding);
        assert_eq!(s.motion(15.0 + 40.0, 0.0), [vk::RIGHT; 3]);
        assert_eq!(s.motion(15.0, 0.0), [vk::LEFT; 3]);
    }

    #[test]
    fn vertical_slide_changes_lines() {
        let mut s = Slide::new(0.0, 0.0, 1.0);
        s.motion(0.0, 15.0);
        assert_eq!(s.motion(4.0, 45.0), [vk::DOWN]);
    }
}
