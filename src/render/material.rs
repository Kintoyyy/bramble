//! Controls after Google's Material Design 3: switches, sliders, segmented buttons, chips, tabs
//! and grouped lists. Sizes are the published ones, in density-independent pixels.

use super::*;

/// Material's check mark, in the icon font that Windows has.
const CHECK: &str = "\u{E73E}";

#[derive(Clone, Copy, PartialEq)]
pub enum Button {
    /// The one that is expected.
    Filled,
    Tonal,
    Outlined,
    /// Only its text, until it is touched.
    Text,
    /// Outlined, for things that cannot be undone.
    Danger,
}

impl Theme {
    /// Material's "secondary container": the accent, toned down, for what is chosen.
    pub fn tonal(&self) -> Ink {
        blend_ink(self.special, self.accent_ink(), 0.42)
    }

    pub(super) fn outline(&self) -> Ink {
        (self.legend, 0.55)
    }
}

fn blend_ink(a: Ink, b: Ink, t: f32) -> Ink {
    (mix(a.0, b.0, t), a.1 + (b.1 - a.1) * t)
}

impl Painter {
    pub(super) fn fill(&self, rt: &ID2D1RenderTarget, r: Rect, radius: f32, ink: Ink) -> Result<()> {
        let radius = radius.min(r.h / 2.0).min(r.w / 2.0);
        unsafe { rt.FillRoundedRectangle(&rounded(r, radius), &self.solid(rt, ink.0, ink.1)?) };
        Ok(())
    }

    pub(super) fn stroke(&self, rt: &ID2D1RenderTarget, r: Rect, radius: f32, ink: Ink, width: f32) -> Result<()> {
        let radius = radius.min(r.h / 2.0).min(r.w / 2.0);
        unsafe { rt.DrawRoundedRectangle(&rounded(r.inset(width / 2.0), radius), &self.solid(rt, ink.0, ink.1)?, width, None) };
        Ok(())
    }

    /// Draws something, but only the part inside `r`.
    fn within(&self, rt: &ID2D1RenderTarget, r: Rect, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe { rt.PushAxisAlignedClip(&rectf(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        let drawn = draw();
        unsafe { rt.PopAxisAlignedClip() };
        drawn
    }

    /// Text that shrinks to fit, but not to nothing.
    pub(super) fn fitted(&self, rt: &ID2D1RenderTarget, text: &str, font: Font, r: Rect, size: f32, ink: Ink) -> Result<()> {
        let wide = text.chars().count().max(1) as f32 * 0.54;
        self.write(rt, text, font, r, size.min(r.w * 0.98 / wide), ink)
    }

    /// 40 high, with a touchable area that may be larger.
    pub(super) fn button(&self, rt: &ID2D1RenderTarget, area: Rect, title: &str, kind: Button, touched: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let h = area.h.min(40.0 * s);
        let r = Rect { y: (area.center().1 - h / 2.0).round(), h, ..area };
        // Under a finger, buttons get squarer.
        let radius = if touched { 12.0 * s } else { h / 2.0 };
        let (fill, ink) = match kind {
            Button::Filled => (Some(t.accent_ink()), t.on_accent),
            Button::Tonal => (Some(t.tonal()), t.letter),
            Button::Danger => (None, t.locked),
            _ => (None, t.accent_text),
        };
        if let Some(fill) = fill {
            self.fill(rt, r, radius, fill)?;
        }
        if matches!(kind, Button::Outlined | Button::Danger) {
            self.stroke(rt, r, radius, t.outline(), 1.0 * s)?;
        }
        if touched {
            self.fill(rt, r, radius, (ink, 0.14))?;
        }
        self.fitted(rt, title, Font::Word, r.inset(8.0 * s), 14.5 * s, (ink, 1.0))
    }

    /// An icon without a container; touching it shows a round one.
    pub(super) fn icon_button(&self, rt: &ID2D1RenderTarget, area: Rect, icon: &str, size: f32, ink: Ink, touched: bool, s: f32) -> Result<()> {
        if touched {
            let d = (40.0 * s).min(area.w).min(area.h);
            let (x, y) = area.center();
            self.fill(rt, Rect::new(x - d / 2.0, y - d / 2.0, d, d), d / 2.0, (ink.0, 0.16))?;
        }
        self.write(rt, icon, Font::Icon, area, size, ink)
    }

    /// A tab; the one that is open has a line under its name. All of them stand on one line.
    pub(super) fn tab(&self, rt: &ID2D1RenderTarget, r: Rect, title: &str, open: bool, touched: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let room = Rect { x: r.x + 4.0 * s, w: r.w - 8.0 * s, ..r };
        if touched {
            self.fill(rt, room, 8.0 * s, (t.letter, 0.10))?;
        }
        let size = (15.0 * s).min(room.w * 0.98 / (title.chars().count() as f32 * 0.54));
        self.write(rt, title, Font::Word, room, size, if open { (t.accent_text, 1.0) } else { (t.legend, 1.0) })?;
        if open {
            let w = (title.chars().count() as f32 * size * 0.54).max(24.0 * s);
            let line = Rect::new(r.center().0 - w / 2.0, r.bottom() - 3.0 * s, w, 6.0 * s);
            self.within(rt, Rect { h: 3.0 * s, ..line }, || self.fill(rt, line, 3.0 * s, (t.accent_text, 1.0)))?;
        }
        Ok(())
    }

    pub(super) fn divider(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32) -> Result<()> {
        unsafe { rt.FillRectangle(&rectf(Rect::new(x, y, w, 1.0)), &self.solid(rt, self.theme.legend, 0.28)?) };
        Ok(())
    }

    /// One row of a list. Only the outer corners of the list are really round.
    pub(super) fn list_item(&self, rt: &ID2D1RenderTarget, r: Rect, first: bool, last: bool, ink: Ink, s: f32) -> Result<()> {
        let radius = |outer: bool| if outer { 20.0 * s } else { 4.0 * s };
        let half = (r.h / 2.0).round();
        let (top, low) = (Rect { h: half, ..r }, Rect { y: r.y + half, h: r.h - half, ..r });
        self.within(rt, top, || self.fill(rt, r, radius(first), ink))?;
        self.within(rt, low, || self.fill(rt, r, radius(last), ink))
    }

    /// 52 x 32; the handle grows and gets a check mark when it is on.
    pub(super) fn switch(&self, rt: &ID2D1RenderTarget, r: Rect, on: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let radius = r.h / 2.0;
        let handle = if on { r.h * 0.75 } else { r.h * 0.5 };
        let x = if on { r.right() - radius } else { r.x + radius };
        let spot = Rect::new(x - handle / 2.0, r.center().1 - handle / 2.0, handle, handle);
        if on {
            self.fill(rt, r, radius, (t.accent, 1.0))?;
            self.fill(rt, spot, handle / 2.0, (t.on_accent, 1.0))?;
            return self.write(rt, CHECK, Font::Icon, spot, handle * 0.58, (t.accent, 1.0));
        }
        self.fill(rt, r, radius, (t.legend, 0.14))?;
        self.stroke(rt, r, radius, (t.legend, 0.9), 2.0 * s)?;
        self.fill(rt, spot, handle / 2.0, (t.legend, 1.0))
    }

    /// An upright handle in a gap of a thick track, and a dot where the track ends.
    /// With `colors` the track shows what each place stands for.
    pub(super) fn slider(&self, rt: &ID2D1RenderTarget, r: Rect, part: f32, colors: &[u32], held: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let y = r.center().1;
        let thick = 16.0 * s;
        let track = Rect::new(r.x, (y - thick / 2.0).round(), r.w, thick);
        let x = r.x + r.w * part;
        let gap = 8.0 * s;
        let parts = [
            (Rect { w: x - gap - track.x, ..track }, t.accent_ink()),
            (Rect { x: x + gap, w: track.right() - x - gap, ..track }, (t.accent, 0.30)),
        ];
        for (visible, ink) in parts.into_iter().filter(|(v, _)| v.w > 1.0) {
            self.within(rt, visible, || {
                if colors.is_empty() {
                    return self.fill(rt, track, thick / 2.0, ink);
                }
                let last = (colors.len() - 1) as f32;
                let stops: Vec<_> = colors.iter().enumerate().map(|(i, c)| (i as f32 / last, *c, 1.0)).collect();
                let brush = self.linear(rt, v(track.x, y), v(track.right(), y), &stops)?;
                unsafe { rt.FillRoundedRectangle(&rounded(track, thick / 2.0), &brush) };
                self.stroke(rt, track, thick / 2.0, (t.legend, 0.35), 1.0)
            })?;
        }
        if colors.is_empty() && track.right() - x > 2.0 * gap {
            let d = 4.0 * s;
            self.fill(rt, Rect::new(track.right() - d * 1.5, y - d / 2.0, d, d), d / 2.0, (t.accent, 1.0))?;
        }
        let (w, h) = (if held { 2.0 } else { 4.0 } * s, (40.0 * s).min(r.h * 0.9));
        let hex = if colors.is_empty() { t.accent } else { t.letter };
        self.fill(rt, Rect::new(x - w / 2.0, y - h / 2.0, w, h), w / 2.0, (hex, 1.0))
    }

    /// Choices side by side in one outline; the chosen one is filled and ticked.
    pub(super) fn segments(&self, rt: &ID2D1RenderTarget, cells: &[Rect], names: &[&str], chosen: usize, touched: Option<usize>, s: f32) -> Result<()> {
        let t = &self.theme;
        let (Some(a), Some(b)) = (cells.first(), cells.last()) else { return Ok(()) };
        let h = a.h.min(36.0 * s);
        let all = Rect::new(a.x, (a.center().1 - h / 2.0).round(), b.right() - a.x, h);
        for (i, cell) in cells.iter().enumerate() {
            let cell = Rect { y: all.y, h, ..*cell };
            if i == chosen {
                self.within(rt, cell, || self.fill(rt, all, h / 2.0, t.tonal()))?;
            }
            if touched == Some(i) {
                self.within(rt, cell, || self.fill(rt, all, h / 2.0, (t.letter, 0.12)))?;
            }
            if i > 0 {
                let line = Rect { w: 1.0, ..cell };
                unsafe { rt.FillRectangle(&rectf(line), &self.solid(rt, t.outline().0, t.outline().1)?) };
            }
            let mut room = cell.inset(5.0 * s);
            let size = 13.5 * s;
            let wide = names[i].chars().count() as f32 * size * 0.54;
            if i == chosen {
                // Tick and name are in the middle together.
                let tick = 16.0 * s;
                let start = (room.center().0 - (wide + tick) / 2.0).max(room.x);
                self.write(rt, CHECK, Font::Icon, Rect { x: start, w: tick * 0.8, ..room }, 11.0 * s, (t.letter, 1.0))?;
                room = Rect { x: start + tick, w: (wide * 1.04).min(room.right() - start - tick), ..room };
            }
            self.fitted(rt, names[i], Font::Word, room, size, (t.letter, 1.0))?;
        }
        self.stroke(rt, all, h / 2.0, t.outline(), 1.0 * s)
    }

    /// 32 high, for choosing what to see.
    pub(super) fn chip(&self, rt: &ID2D1RenderTarget, area: Rect, title: &str, on: bool, touched: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let h = area.h.min(34.0 * s);
        let r = Rect { y: (area.center().1 - h / 2.0).round(), h, ..area };
        if on {
            self.fill(rt, r, 8.0 * s, t.tonal())?;
        } else {
            self.stroke(rt, r, 8.0 * s, t.outline(), 1.0 * s)?;
        }
        if touched {
            self.fill(rt, r, 8.0 * s, (t.letter, 0.12))?;
        }
        let mut room = r.inset(6.0 * s);
        if on {
            self.write(rt, CHECK, Font::Icon, Rect { w: 16.0 * s, ..room }, 11.0 * s, (t.letter, 1.0))?;
            room = Rect { x: room.x + 16.0 * s, w: room.w - 16.0 * s, ..room };
        }
        self.fitted(rt, title, Font::Word, room, 14.0 * s, (t.letter, 1.0))
    }
}
