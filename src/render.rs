//! Draws the keyboard with Direct2D, in whichever theme the painter is set to.
//!
//! `paint_base` draws every key at rest on a transparent picture that the window keeps.
//! `paint_frame` puts a frame together: background, the kept picture, and on top of it
//! whatever is pressed, lit, moving or touched right now.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::layout::{Action, Control, Layout, Mode, Pad, PlacedKey, Rect, WIN_LOGO, Wheel, WheelPart, Zone, vk};
use crate::mods::{Latch, Mod, Mods};
use crate::motion::Fx;
use crate::clips::Pixels;
use crate::hold::Popup;
use crate::settings::{Item, Settings};
use crate::theme::{Ink, OwnTheme, Style, Theme, mix};

mod material;
mod pages;
pub use pages::{ClipView, LARGE};

/// What the kept picture depends on besides the layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub fn_on: bool,
    pub shift: bool,
    pub caps: bool,
}

impl Look {
    pub fn of(mods: &Mods, caps: bool) -> Self {
        Self { fn_on: mods.active(Mod::Fn), shift: mods.active(Mod::Shift), caps }
    }
}

/// Word suggestions, shown over the left part of the action bar.
#[derive(Clone, Copy)]
pub struct Strip<'a> {
    pub words: &'a [String],
    /// The one that will replace what was typed.
    pub marked: Option<usize>,
    pub pressed: Option<usize>,
}

/// Everything that can change from frame to frame.
#[derive(Clone, Copy)]
pub struct Live<'a> {
    pub fx: &'a Fx,
    pub mods: &'a Mods,
    pub caps: bool,
    pub select: bool,
    /// The clipboard is open beside the keys.
    pub clips: bool,
    /// The command keys are open.
    pub commands: bool,
    pub contacts: &'a [(f32, f32)],
    pub pad_left: bool,
    pub pad_right: bool,
    pub strip: Option<Strip<'a>>,
    /// Other characters of a key that is held.
    pub popup: Option<&'a Popup>,
    /// The part of the scroll strip that is held, and where.
    pub wheel: Option<(WheelPart, f32)>,
    /// Name of the button being pressed.
    pub caption: Option<&'a str>,
}

/// Part of the blurred wallpaper that is behind the window.
pub type Frost<'a> = Option<(&'a ID2D1Bitmap, D2D_RECT_F)>;

#[derive(Clone, Copy, PartialEq)]
enum Light {
    None,
    Off,
    /// Applies to the next key only.
    Next,
    Locked,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Font {
    Icon,
    Letter,
    Word,
    /// `Word`, starting at the left instead of centred.
    Label,
    /// Several lines, all letters equally wide, starting at the top left.
    Code,
    /// The same, but breaking long lines.
    Wrapped,
}

pub struct Painter {
    pub theme: Theme,
    /// Letters are always capitals, as on a real keyboard.
    pub capitals: bool,
    /// 1 is normal.
    letter_size: f32,
    /// 0 for square corners, 1 for as round as they get.
    roundness: f32,
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    fonts: Rc<RefCell<HashMap<(Font, u32), IDWriteTextFormat>>>,
    brushes: Rc<RefCell<Brushes>>,
}

/// Creating a brush costs far more than drawing with it, so they are kept.
/// They belong to one window's render target; see `Painter::forget_brushes`.
#[derive(Default)]
struct Brushes {
    solid: HashMap<(u32, u32), ID2D1SolidColorBrush>,
    linear: HashMap<Vec<(u32, u32, u32)>, ID2D1LinearGradientBrush>,
    /// Pictures from the clipboard, by whatever number the caller gives them.
    pictures: HashMap<u64, ID2D1Bitmap>,
}

type Stops = [(f32, u32, f32)];

fn color(hex: u32, a: f32) -> D2D1_COLOR_F {
    let c = |shift: u32| ((hex >> shift) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}
fn rectf(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn fade([top, bottom]: [Ink; 2]) -> [(f32, u32, f32); 2] {
    [(0.0, top.0, top.1), (1.0, bottom.0, bottom.1)]
}
fn rounded(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: rectf(r), radiusX: radius, radiusY: radius }
}
fn is_icon(s: &str) -> bool {
    s.chars().next().is_some_and(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
}
/// Animated opacities in a few steps, so that they do not each need a brush of their own.
fn step(a: f32) -> f32 {
    (a.clamp(0.0, 1.0) * 24.0).round() / 24.0
}

impl Painter {
    pub fn new(theme: Theme) -> Result<Self> {
        unsafe {
            Ok(Self {
                theme,
                capitals: false,
                letter_size: 1.0,
                roundness: 0.45,
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                dwrite: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                fonts: Rc::default(),
                brushes: Rc::default(),
            })
        }
    }

    /// `own` are the user's own themes.
    pub fn use_settings(&mut self, s: &Settings, own: &[OwnTheme]) {
        self.theme = s.theme(own);
        self.capitals = s.on(Item::Labels);
        self.letter_size = s.letter_size();
        self.roundness = s.roundness();
    }

    /// The same painter in a different theme.
    fn dressed(&self, theme: Theme) -> Self {
        Self {
            theme,
            d2d: self.d2d.clone(),
            dwrite: self.dwrite.clone(),
            fonts: self.fonts.clone(),
            brushes: self.brushes.clone(),
            ..*self
        }
    }

    pub fn factory(&self) -> &ID2D1Factory {
        &self.d2d
    }

    /// Must be called before drawing to a different render target.
    pub fn forget_brushes(&self) {
        self.brushes.take();
    }

    // ---- drawing helpers -------------------------------------------------

    fn solid(&self, rt: &ID2D1RenderTarget, hex: u32, a: f32) -> Result<ID2D1SolidColorBrush> {
        let solid = &mut self.brushes.borrow_mut().solid;
        if let Some(b) = solid.get(&(hex, a.to_bits())) {
            return Ok(b.clone());
        }
        let b = unsafe { rt.CreateSolidColorBrush(&color(hex, a), None)? };
        solid.insert((hex, a.to_bits()), b.clone());
        Ok(b)
    }

    fn stops(&self, rt: &ID2D1RenderTarget, stops: &Stops) -> Result<ID2D1GradientStopCollection> {
        let stops: Vec<_> = stops
            .iter()
            .map(|&(position, hex, a)| D2D1_GRADIENT_STOP { position, color: color(hex, a) })
            .collect();
        unsafe { rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }

    /// A picture on the GPU, kept until `forget_pictures`.
    fn picture(&self, rt: &ID2D1RenderTarget, number: u64, p: &Pixels) -> Result<ID2D1Bitmap> {
        let kept = &mut self.brushes.borrow_mut().pictures;
        if let Some(b) = kept.get(&number) {
            return Ok(b.clone());
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let size = D2D_SIZE_U { width: p.width, height: p.height };
        let b = unsafe { rt.CreateBitmap(size, Some(p.data.as_ptr().cast()), p.width * 4, &props)? };
        kept.insert(number, b.clone());
        Ok(b)
    }

    /// Lets go of the pictures that `keep` does not want any more.
    pub fn forget_pictures(&self, keep: impl Fn(u64) -> bool) {
        self.brushes.borrow_mut().pictures.retain(|n, _| keep(*n));
    }

    fn linear(&self, rt: &ID2D1RenderTarget, from: Vector2, to: Vector2, stops: &Stops) -> Result<ID2D1LinearGradientBrush> {
        // One brush per set of colours; only its position changes from key to key.
        let id: Vec<_> = stops.iter().map(|(at, hex, a)| (at.to_bits(), *hex, a.to_bits())).collect();
        let linear = &mut self.brushes.borrow_mut().linear;
        if let Some(b) = linear.get(&id) {
            unsafe {
                b.SetStartPoint(from);
                b.SetEndPoint(to);
            }
            return Ok(b.clone());
        }
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to };
        let b = unsafe { rt.CreateLinearGradientBrush(&props, None, &self.stops(rt, stops)?)? };
        linear.insert(id, b.clone());
        Ok(b)
    }

    fn vertical(&self, rt: &ID2D1RenderTarget, r: Rect, stops: &Stops) -> Result<ID2D1LinearGradientBrush> {
        self.linear(rt, v(r.x, r.y), v(r.x, r.bottom()), stops)
    }

    fn glow(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, radius: f32, hex: u32, a: f32) -> Result<()> {
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: v(x, y),
            gradientOriginOffset: v(0.0, 0.0),
            radiusX: radius,
            radiusY: radius,
        };
        let stops = self.stops(rt, &[(0.0, hex, a), (0.35, hex, a * 0.45), (1.0, hex, 0.0)])?;
        unsafe {
            let brush = rt.CreateRadialGradientBrush(&props, None, &stops)?;
            rt.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: radius, radiusY: radius }, &brush);
        }
        Ok(())
    }

    fn format(&self, font: Font, size: f32) -> Result<IDWriteTextFormat> {
        let size = size.round().max(6.0);
        let mut fonts = self.fonts.borrow_mut();
        if let Some(f) = fonts.get(&(font, size as u32)) {
            return Ok(f.clone());
        }
        let (family, weight): (PCWSTR, _) = match font {
            Font::Icon => (w!("Segoe Fluent Icons"), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Letter => (w!("Segoe UI Variable Display"), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Code | Font::Wrapped => (w!("Cascadia Mono"), DWRITE_FONT_WEIGHT_NORMAL),
            _ => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_MEDIUM),
        };
        let normal = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        unsafe {
            let f = self.dwrite.CreateTextFormat(family, None, weight, normal.0, normal.1, size, w!("en-us"))?;
            let leading = matches!(font, Font::Label | Font::Code | Font::Wrapped);
            f.SetTextAlignment(if leading { DWRITE_TEXT_ALIGNMENT_LEADING } else { DWRITE_TEXT_ALIGNMENT_CENTER })?;
            let top = matches!(font, Font::Code | Font::Wrapped);
            f.SetParagraphAlignment(if top { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if font == Font::Wrapped { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            fonts.insert((font, size as u32), f.clone());
            Ok(f)
        }
    }

    fn write(&self, rt: &ID2D1RenderTarget, s: &str, font: Font, r: Rect, size: f32, (hex, a): Ink) -> Result<()> {
        if s.is_empty() {
            return Ok(());
        }
        let format = self.format(font, size)?;
        let utf16: Vec<u16> = s.encode_utf16().collect();
        let put = |r: Rect, hex: u32, a: f32| -> Result<()> {
            let (o, m) = (D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            unsafe { rt.DrawText(&utf16, &format, &rectf(r), &self.solid(rt, hex, a)?, o, m) };
            Ok(())
        };
        if self.theme.text_shadow > 0.0 {
            let d = (size * 0.06).max(1.0);
            put(Rect { y: r.y + d, ..r }, 0x000000, self.theme.text_shadow * a)?;
        }
        put(r, hex, a)
    }

    /// Icon or text, whichever it is.
    fn label(&self, rt: &ID2D1RenderTarget, s: &str, r: Rect, size: f32, ink: Ink) -> Result<()> {
        let font = match (is_icon(s), s.chars().count()) {
            (true, _) => Font::Icon,
            (_, 1) => Font::Letter,
            _ => Font::Word,
        };
        self.write(rt, s, font, r, size, ink)
    }

    // ---- caps ------------------------------------------------------------

    /// `radius` in 96-DPI units.
    fn flat_cap(&self, rt: &ID2D1RenderTarget, r: Rect, fill: Ink, radius: f32, s: f32) -> Result<()> {
        let t = &self.theme;
        let radius = (radius * s).min(r.h * 0.5).min(r.w * 0.5);
        unsafe {
            if t.shadow > 0.0 {
                let below = Rect { y: r.y + 1.5 * s, ..r };
                rt.FillRoundedRectangle(&rounded(below, radius), &self.solid(rt, 0x000000, t.shadow)?);
            }
            rt.FillRoundedRectangle(&rounded(r, radius), &self.solid(rt, fill.0, fill.1)?);
            rt.DrawRoundedRectangle(&rounded(r.inset(0.5), radius), &self.vertical(rt, r, &fade(t.rim))?, 1.0, None);
        }
        Ok(())
    }

    /// The glossy BlackBerry cap.
    fn sculpted_cap(&self, rt: &ID2D1RenderTarget, face: Rect, left_half: bool, hex: u32, pressed: bool, s: f32) -> Result<()> {
        let r = Rect::new(face.x + 0.5, face.y, face.w - 1.0, face.h);
        let radius = 3.5 * s;
        let dark = |hex, by| mix(hex, 0x000000, by);
        let body: &Stops = if pressed {
            let lit = self.theme.accent;
            &[(0.0, dark(lit, 0.72), 1.0), (0.5, dark(lit, 0.45), 1.0), (1.0, dark(lit, 0.10), 1.0)]
        } else {
            &[(0.0, mix(hex, 0xFFFFFF, 0.11), 1.0), (0.10, hex, 1.0), (0.50, dark(hex, 0.47), 1.0), (0.54, dark(hex, 0.68), 1.0), (1.0, dark(hex, 0.91), 1.0)]
        };
        unsafe {
            rt.FillRoundedRectangle(&rounded(r, radius), &self.vertical(rt, r, body)?);

            // The ridge: a crescent leaning towards the middle of the keyboard.
            let reach = r.w.min(r.h * 1.15);
            let (edge, dir) = if left_half { (r.x, 1.0) } else { (r.right(), -1.0) };
            let start = v(edge + dir * reach * 0.86, r.y + 1.0);
            let end = v(edge + dir * reach * 0.04, r.bottom() - 1.0);
            let bend = v(edge + dir * reach * 0.62, r.y + r.h * 0.74);
            let ridge = |closed: bool| -> Result<ID2D1PathGeometry> {
                let g = self.d2d.CreatePathGeometry()?;
                let sink = g.Open()?;
                sink.BeginFigure(start, if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: bend, point2: end });
                if closed {
                    sink.AddLine(v(edge + dir * radius * 0.4, r.y + 1.0));
                }
                sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                sink.Close()?;
                Ok(g)
            };
            let k = if pressed { 0.6 } else { 1.0 };
            let sheen = self.linear(
                rt,
                v(edge, r.y),
                v(edge + dir * reach * 0.8, r.bottom()),
                &[(0.0, 0xFFFFFF, 0.20 * k), (0.55, 0xFFFFFF, 0.07 * k), (1.0, 0xFFFFFF, 0.0)],
            )?;
            rt.FillGeometry(&ridge(true)?, &sheen, None);
            let crest = self.vertical(rt, r, &[(0.0, 0xFFFFFF, 0.05), (0.6, 0xFFFFFF, 0.26 * k), (1.0, 0xFFFFFF, 0.03)])?;
            rt.DrawGeometry(&ridge(false)?, &crest, 1.0 * s, None);

            let rim = self.vertical(rt, r, &[(0.0, 0xFFFFFF, 0.38), (0.12, 0xFFFFFF, 0.08), (1.0, 0x000000, 0.9)])?;
            rt.DrawRoundedRectangle(&rounded(r.inset(0.5), radius), &rim, 1.0, None);
        }
        Ok(())
    }

    /// `rest` is its colour when not pressed; glossy caps get their own kind of pressed look.
    #[allow(clippy::too_many_arguments)]
    fn cap(&self, rt: &ID2D1RenderTarget, face: Rect, left_half: bool, rest: Ink, fill: Ink, down: bool, s: f32) -> Result<()> {
        if self.theme.sculpted() {
            return self.sculpted_cap(rt, face, left_half, rest.0, down, s);
        }
        self.flat_cap(rt, face, fill, self.radius(), s)
    }

    /// Of a key's corners, in 96-DPI units.
    fn radius(&self) -> f32 {
        28.0 * self.roundness.powf(1.4)
    }

    /// BlackBerry caps touch each other; the other themes leave space around them.
    fn face(&self, k: &PlacedKey, s: f32) -> Rect {
        if self.theme.sculpted() && k.zone != Zone::Bar {
            let fret = (4.0 * s).round();
            // All the way to the edge of the keyboard, but not across the gap between halves.
            let (left, right) = (k.face.x - k.hit.x, k.hit.right() - k.face.right());
            let gap = left.min(right) * 2.5;
            let x = if left <= gap { k.hit.x } else { k.face.x - right };
            let to = if right <= gap { k.hit.right() } else { k.face.right() + left };
            return Rect::new(x + 0.5, k.hit.y + fret, to - x - 1.0, k.hit.h - fret);
        }
        k.face
    }

    /// Draws one key, `press` 0 at rest to 1 fully down (a little more or less while bouncing).
    fn key(&self, rt: &ID2D1RenderTarget, l: &Layout, k: &PlacedKey, look: Look, light: Light, press: f32) -> Result<()> {
        let s = l.scale;
        let f = self.face(k, s);
        if press.abs() > 0.004 {
            let (cx, cy) = f.center();
            let size = 1.0 - press * if k.zone == Zone::Bar { 0.10 } else { 0.055 };
            unsafe { rt.SetTransform(&Matrix3x2 { M11: size, M12: 0.0, M21: 0.0, M22: size, M31: cx * (1.0 - size), M32: cy * (1.0 - size) }) };
        }
        let drawn = self.key_at(rt, l, k, f, look, light, press.clamp(0.0, 1.0));
        if press.abs() > 0.004 {
            unsafe { rt.SetTransform(&Matrix3x2::identity()) };
        }
        drawn
    }

    #[allow(clippy::too_many_arguments)]
    fn key_at(&self, rt: &ID2D1RenderTarget, l: &Layout, k: &PlacedKey, f: Rect, look: Look, light: Light, press: f32) -> Result<()> {
        let (t, s) = (&self.theme, l.scale);
        let on = matches!(light, Light::Next | Light::Locked);
        let enter = k.key.action == Action::Key(vk::RETURN);
        let types = k.key.char().is_some() || k.key.action == Action::Key(vk::SPACE);
        let rest = match k.zone {
            _ if on => t.active(),
            Zone::Bar => (t.special.0, 0.0),
            _ if enter => t.accent_ink(),
            Zone::Nav if self.in_direction_pad(l, k) => t.key,
            Zone::Keys if types => t.key,
            _ => t.special,
        };
        let press = step(press);
        let fill = t.pressed(rest, press);
        if enter && k.zone == Zone::Keys && !t.sculpted() {
            // Fully round, as on Google's keyboard, unless square corners are wanted.
            self.flat_cap(rt, f, fill, if self.roundness > 0.0 { f.h } else { 0.0 }, s)?;
        } else if k.zone != Zone::Bar {
            self.cap(rt, f, k.left_half, if types { t.key } else { t.special }, fill, press > 0.5, s)?;
        } else if fill.1 > 0.02 {
            let radius = (12.0 * s).min(f.h * 0.4);
            unsafe { rt.FillRoundedRectangle(&rounded(f, radius), &self.solid(rt, fill.0, fill.1)?) };
        }

        let filled = !t.sculpted() && (press > 0.4 || on || (enter && k.zone != Zone::Bar));
        let main = if filled { t.on(fill) } else { t.letter };
        self.content(rt, l, k, f, look, main, filled)?;
        if k.zone == Zone::Bar { Ok(()) } else { self.light(rt, f, s, light) }
    }

    /// The arrows and what is between them, on the navigation page.
    fn in_direction_pad(&self, l: &Layout, k: &PlacedKey) -> bool {
        let find = |code| l.keys.iter().find(|k| k.zone == Zone::Nav && k.key.action == Action::Key(code)).map(|k| k.hit);
        let (Some(up), Some(down), Some(left), Some(right)) = (find(vk::UP), find(vk::DOWN), find(vk::LEFT), find(vk::RIGHT)) else {
            return false;
        };
        let (x, y) = k.hit.center();
        x > left.x && x < right.right() && y > up.y && y < down.bottom()
    }

    #[allow(clippy::too_many_arguments)]
    fn content(&self, rt: &ID2D1RenderTarget, l: &Layout, k: &PlacedKey, f: Rect, look: Look, main: u32, filled: bool) -> Result<()> {
        let (t, s) = (&self.theme, l.scale);
        let fn_label = look.fn_on && !k.key.fn_label.is_empty();
        let label = if fn_label { k.key.fn_label } else { k.key.label };
        let word_size = |by: f32| (by * if k.zone == Zone::Keys { self.letter_size } else { 1.0 }).min(f.w * 0.84 / (label.chars().count() as f32 * 0.56));

        if k.zone == Zone::Bar {
            let quiet = if filled { 1.0 } else { 0.86 };
            if matches!(k.key.action, Action::Control(Control::Mode(_) | Control::Trackpad)) {
                return self.screen_icon(rt, k.key.action, f, s, (main, quiet));
            }
            let red = label == "\u{E71A}" && !filled;
            let media = l.media.contains(k.hit.center().0, k.hit.center().1) && !filled;
            let ink = (if red { t.locked } else if media { t.accent_text } else { main }, if media { 1.0 } else { quiet });
            let size = if is_icon(label) { 19.0 * s } else { word_size(15.0 * s) };
            return self.label(rt, label, f, size.min(f.w * 0.5), ink);
        }
        if k.zone == Zone::Nav {
            // Icon with its name underneath.
            let closes = matches!(k.key.name, "Close tab" | "Close app") && !filled;
            let ink = (if closes { t.locked } else { main }, 1.0);
            let name_h = (f.h * 0.34).min(24.0 * s);
            let top = Rect { h: f.h - name_h * 0.86, ..f };
            if label == WIN_LOGO {
                self.windows_logo(rt, top, s, ink.0)?;
            } else {
                let size = if is_icon(label) { (f.h * 0.34).min(24.0 * s) } else { (f.h * 0.27).min(18.0 * s) };
                self.label(rt, label, top, size, ink)?;
            }
            let below = Rect { y: f.bottom() - name_h - f.h * 0.06, h: name_h, ..f };
            let size = (12.5 * s).min(name_h * 0.72).min(f.w * 0.92 / (k.key.name.chars().count() as f32 * 0.54));
            return self.write(rt, k.key.name, Font::Word, below, size, (if filled { main } else { t.legend }, 1.0));
        }

        if label == WIN_LOGO {
            return self.windows_logo(rt, f, s, main);
        }
        if k.key.action == Action::Key(vk::SPACE) {
            return self.space_hint(rt, f, s);
        }
        // What a key does with Fn, where there is no key of its own for it. F1 to F12 and the
        // rarely used ones show when Fn is on.
        let hint = if k.key.fn_label == WIN_LOGO { "Win" } else { k.key.fn_label };
        if l.mode != Mode::Full && !look.fn_on && (1..=4).contains(&hint.chars().count()) && !is_icon(hint) && !hint.starts_with('F') {
            let size = (f.h * 0.22).min(13.0 * s).min(f.w * 0.5 / (hint.chars().count() as f32 * 0.6));
            let w = size * (hint.chars().count() as f32 * 0.6 + 0.5);
            let corner = Rect::new(f.right() - w - f.w * 0.04, f.y + f.h * 0.04, w, f.h * 0.3);
            self.write(rt, hint, Font::Word, corner, size, (if filled { main } else { t.legend }, 0.8))?;
        }
        let hex = if fn_label && !filled { t.accent_text } else { main };
        // With Fn on, keys without a second job step back.
        let a = if look.fn_on && !fn_label && k.key.char().is_some() { 0.38 } else { 1.0 };
        if is_icon(label) {
            return self.label(rt, label, f, ((f.h * 0.36).min(21.0 * s) * self.letter_size).min(f.w * 0.5).min(f.h * 0.5), (hex, a));
        }
        let letter_size = ((f.h * 0.42).min(f.w * 0.52).min(30.0 * s) * self.letter_size).min(f.h * 0.6).min(f.w * 0.7);
        if label.chars().count() > 1 {
            return self.label(rt, label, f, word_size(15.0 * s).min(f.h * 0.4), (hex, a));
        }
        if fn_label {
            return self.label(rt, label, f, letter_size, (hex, a));
        }
        if !k.key.shift.is_empty() {
            if look.shift {
                return self.label(rt, k.key.shift, f, letter_size * 0.92, (hex, a));
            }
            let small = ((f.h * 0.24).min(15.0 * s) * self.letter_size).min(f.h * 0.3);
            let top = Rect::new(f.x, f.y + f.h * 0.09, f.w, f.h * 0.30);
            let low = Rect::new(f.x, f.y + f.h * 0.34, f.w, f.h * 0.60);
            self.label(rt, k.key.shift, top, small, (if filled { main } else { t.legend }, a))?;
            return self.label(rt, label, low, letter_size * 0.86, (hex, a));
        }
        let upper = self.capitals || look.shift != look.caps;
        let label = if upper { label.to_uppercase() } else { label.into() };
        self.label(rt, &label, f, letter_size, (hex, a))
    }

    /// Dot in the corner of keys that can stay on: red when locked.
    fn light(&self, rt: &ID2D1RenderTarget, f: Rect, s: f32, light: Light) -> Result<()> {
        let bulb = self.theme.sculpted();
        let (hex, a) = match light {
            Light::Locked => (if bulb { self.theme.locked } else { self.theme.on(self.theme.active()) }, 1.0),
            Light::Next if bulb => (self.theme.accent, 1.0),
            Light::Off if bulb => (0x5A1A17, 0.9),
            _ => return Ok(()),
        };
        let r = 3.0 * s;
        let (x, y) = (f.right() - 11.0 * s, f.y + 11.0 * s);
        if light != Light::Off && bulb {
            self.glow(rt, x, y, r * 4.5, hex, 0.85)?;
        }
        unsafe {
            let dot = D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r };
            rt.FillEllipse(&dot, &self.solid(rt, hex, a)?);
        }
        Ok(())
    }

    fn windows_logo(&self, rt: &ID2D1RenderTarget, f: Rect, s: f32, hex: u32) -> Result<()> {
        let size = (f.h * 0.26).min(f.w * 0.4).round();
        let gap = (1.5 * s).round().max(1.0);
        let (cx, cy) = f.center();
        let pane = (size - gap) / 2.0;
        let brush = self.solid(rt, hex, 1.0)?;
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let x = (cx - size / 2.0 + dx * (pane + gap)).round();
            let y = (cy - size / 2.0 + dy * (pane + gap)).round();
            unsafe { rt.FillRectangle(&rectf(Rect::new(x, y, pane, pane)), &brush) };
        }
        Ok(())
    }

    fn space_hint(&self, rt: &ID2D1RenderTarget, f: Rect, s: f32) -> Result<()> {
        // Sliding along the space bar moves the cursor; hint at it quietly.
        let size = (f.h * 0.2).min(12.0 * s);
        let (cx, _) = f.center();
        let reach = (f.w * 0.36).min(90.0 * s);
        for (icon, x) in [("\u{E76B}", cx - reach), ("\u{E76C}", cx + reach)] {
            self.label(rt, icon, Rect::new(x - size, f.y, size * 2.0, f.h), size, (self.theme.legend, 0.5))?;
        }
        Ok(())
    }

    /// Little pictures of the screen with the keyboard or trackpad filled in.
    fn screen_icon(&self, rt: &ID2D1RenderTarget, action: Action, f: Rect, s: f32, (hex, a): Ink) -> Result<()> {
        let ink = self.solid(rt, hex, a)?;
        let (cx, cy) = f.center();
        let (w, h) = ((22.0 * s).round(), (16.0 * s).round());
        let screen = Rect::new((cx - w / 2.0).round(), (cy - h / 2.0).round(), w, h);
        let i = screen.inset(3.0 * s);
        let half = i.h * 0.5;
        let low = Rect::new(i.x, i.bottom() - half, i.w, half);
        unsafe {
            rt.DrawRoundedRectangle(&rounded(screen, 3.0 * s), &ink, 1.3 * s, None);
            let fill = |x: f32, y: f32, w: f32, h: f32| {
                rt.FillRoundedRectangle(&rounded(Rect::new(x, y, w, h), 1.0 * s), &ink);
            };
            match action {
                Action::Control(Control::Mode(Mode::Full)) => fill(low.x, low.y, low.w, low.h),
                Action::Control(Control::Mode(Mode::Split)) => {
                    fill(low.x, low.y, low.w * 0.34, low.h);
                    fill(low.right() - low.w * 0.34, low.y, low.w * 0.34, low.h);
                }
                Action::Control(Control::Mode(Mode::Mini)) => fill(low.right() - low.w * 0.46, low.y, low.w * 0.46, low.h),
                _ => {
                    let (y, gap) = (i.bottom() - i.h * 0.3, 1.4 * s);
                    fill(i.x, y, (i.w - gap) / 2.0, i.h * 0.3);
                    fill(i.x + (i.w + gap) / 2.0, y, (i.w - gap) / 2.0, i.h * 0.3);
                }
            }
        }
        Ok(())
    }

    // ---- the rest of the keyboard ----------------------------------------

    fn fret(&self, rt: &ID2D1RenderTarget, r: Rect) -> Result<()> {
        let chrome = [(0.0, 0x74787E, 1.0), (0.35, 0xF3F5F7, 1.0), (0.62, 0xA3A8AF, 1.0), (1.0, 0x2A2C2F, 1.0)];
        unsafe { rt.FillRectangle(&rectf(r), &self.vertical(rt, r, &chrome)?) };
        Ok(())
    }

    /// The strip under the mini keyboard: a bar to move it, a corner to resize it.
    fn handle(&self, rt: &ID2D1RenderTarget, l: &Layout) -> Result<()> {
        let (Some(grip), Some(corner)) = (l.grip, l.resize) else { return Ok(()) };
        let s = l.scale;
        let ink = self.solid(rt, self.theme.legend, 0.75)?;
        let (w, h) = (110.0 * s, 5.0 * s);
        let y = grip.center().1 - h / 2.0 - 2.0 * s;
        let bar = Rect::new((l.width - w) / 2.0, y, w, h);
        unsafe {
            rt.FillRoundedRectangle(&rounded(bar, h / 2.0), &ink);
            let (x, y) = (corner.right() - 9.0 * s, corner.bottom() - 9.0 * s);
            for d in [5.0, 11.0, 17.0] {
                rt.DrawLine(v(x - d * s, y), v(x, y - d * s), &ink, 1.8 * s, None);
            }
        }
        Ok(())
    }

    fn pad(&self, rt: &ID2D1RenderTarget, p: &Pad, s: f32) -> Result<()> {
        let r = p.surface;
        let radius = 14.0 * s;
        if self.theme.sculpted() {
            unsafe {
                let silver = [(0.0, 0xF7F8FA, 1.0), (0.3, 0x82878E, 1.0), (0.55, 0xDFE2E6, 1.0), (0.8, 0x5B5F65, 1.0), (1.0, 0xC3C7CC, 1.0)];
                let ring = self.linear(rt, v(r.x, r.y), v(r.right(), r.bottom()), &silver)?;
                rt.FillRoundedRectangle(&rounded(r, radius), &ring);
                let inner = r.inset(4.0 * s);
                let glass = self.vertical(rt, inner, &[(0.0, 0x2B2D31, 1.0), (0.45, 0x141517, 1.0), (1.0, 0x08090A, 1.0)])?;
                rt.FillRoundedRectangle(&rounded(inner, radius - 3.0 * s), &glass);
                // Reflection across the top of the glass.
                let gloss = Rect::new(inner.x + 6.0 * s, inner.y + 3.0 * s, inner.w - 12.0 * s, inner.h * 0.30);
                let sheen = self.vertical(rt, gloss, &[(0.0, 0xFFFFFF, 0.13), (1.0, 0xFFFFFF, 0.0)])?;
                rt.FillRoundedRectangle(&rounded(gloss, radius - 5.0 * s), &sheen);
            }
        } else {
            let t = &self.theme;
            unsafe {
                rt.FillRoundedRectangle(&rounded(r, radius), &self.solid(rt, t.special.0, t.special.1)?);
                rt.DrawRoundedRectangle(&rounded(r.inset(0.5), radius), &self.vertical(rt, r, &fade(t.rim))?, 1.0, None);
            }
        }
        if let Some(w) = &p.wheel {
            self.wheel(rt, w, s)?;
        }
        self.pad_button(rt, p, true, false, s)?;
        self.pad_button(rt, p, false, false, s)
    }

    /// The scroll strip: an arrow at each end, and a grip in the middle.
    fn wheel(&self, rt: &ID2D1RenderTarget, w: &Wheel, s: f32) -> Result<()> {
        let t = &self.theme;
        let radius = w.face.w / 2.0;
        let fill = if t.sculpted() { (0x1C1D20, 1.0) } else { t.special };
        unsafe {
            rt.FillRoundedRectangle(&rounded(w.face, radius), &self.solid(rt, fill.0, fill.1)?);
            rt.DrawRoundedRectangle(&rounded(w.face.inset(0.5), radius), &self.vertical(rt, w.face, &fade(t.rim))?, 1.0, None);
        }
        for (r, icon) in [(w.up, "\u{E70E}"), (w.down, "\u{E70D}")] {
            self.write(rt, icon, Font::Icon, r, 11.0 * s, (t.letter, 0.85))?;
        }
        let (cx, cy) = w.face.center();
        for i in [-1.0, 0.0, 1.0] {
            let line = Rect::new((cx - 5.0 * s).round(), (cy + i * 5.0 * s - s * 0.8).round(), (10.0 * s).round(), (1.6 * s).round());
            self.fill(rt, line, s, (t.legend, 0.7))?;
        }
        Ok(())
    }

    fn wheel_live(&self, rt: &ID2D1RenderTarget, w: &Wheel, part: WheelPart, y: f32, s: f32) -> Result<()> {
        let t = &self.theme;
        let fill = (t.accent, 1.0);
        let end = |r: Rect, icon: &str| {
            self.fill(rt, r.inset(2.0 * s), r.w / 2.0, fill)?;
            self.write(rt, icon, Font::Icon, r, 11.0 * s, (t.on(fill), 1.0))
        };
        match part {
            WheelPart::Up => end(w.up, "\u{E70E}"),
            WheelPart::Down => end(w.down, "\u{E70D}"),
            WheelPart::Track => {
                let h = 56.0 * s;
                let y = (y - h / 2.0).clamp(w.face.y + 2.0 * s, w.face.bottom() - h - 2.0 * s);
                self.fill(rt, Rect::new(w.face.x + 2.0 * s, y, w.face.w - 4.0 * s, h), w.face.w / 2.0, fill)
            }
        }
    }

    fn pad_button(&self, rt: &ID2D1RenderTarget, p: &Pad, left: bool, down: bool, s: f32) -> Result<()> {
        let r = if left { p.left } else { p.right };
        let fill = self.theme.pressed(self.theme.key, if down { 1.0 } else { 0.0 });
        self.cap(rt, r, left, self.theme.key, fill, down, s)?;
        // A mouse with the matching button filled in.
        let h = (r.h * 0.40).clamp(16.0 * s, 26.0 * s);
        let w = h * 0.68;
        let (cx, cy) = r.center();
        let m = Rect::new((cx - w / 2.0).round(), (cy - h / 2.0).round(), w, h);
        unsafe {
            let ink = self.solid(rt, if down { self.theme.on_accent } else { self.theme.letter }, 0.8)?;
            let half = Rect::new(if left { m.x } else { m.x + w / 2.0 }, m.y, w / 2.0, h * 0.42);
            rt.PushAxisAlignedClip(&rectf(half), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.FillRoundedRectangle(&rounded(m, w / 2.0), &ink);
            rt.PopAxisAlignedClip();
            rt.DrawRoundedRectangle(&rounded(m, w / 2.0), &ink, 1.4 * s, None);
        }
        Ok(())
    }

    // ---- whole keyboard --------------------------------------------------

    fn light_for(action: Action, l: &Layout, live: &Live) -> Light {
        let lit = |on: bool| if on { Light::Next } else { Light::None };
        match action {
            Action::Mod(m) => match (live.mods.latch(m), live.mods.active(m)) {
                (Latch::Locked, _) => Light::Locked,
                (_, true) => Light::Next,
                _ => Light::Off,
            },
            Action::Key(vk::CAPITAL) => if live.caps { Light::Locked } else { Light::Off },
            Action::Select => lit(live.select),
            Action::Control(Control::Mode(m)) => lit(m == l.mode),
            Action::Control(Control::Trackpad) => lit(l.pad.is_some()),
            Action::Control(Control::Navigate) => lit(l.nav),
            Action::Control(Control::Clipboard) => lit(live.clips),
            Action::Control(Control::Commands) => lit(live.commands),
            _ => Light::None,
        }
    }

    /// Everything at rest, on a transparent background.
    pub fn paint_base(&self, rt: &ID2D1RenderTarget, l: &Layout, look: Look) -> Result<()> {
        unsafe {
            // ClearType needs an opaque background; greyscale works on glass as well.
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            rt.Clear(Some(&color(0, 0.0)));
        }
        for k in &l.keys {
            let bulb = matches!(k.key.action, Action::Mod(_) | Action::Key(vk::CAPITAL));
            self.key(rt, l, k, look, if bulb { Light::Off } else { Light::None }, 0.0)?;
        }
        if let Some(p) = &l.pad {
            self.pad(rt, p, l.scale)?;
        }
        self.handle(rt, l)
    }

    pub fn paint_background(&self, rt: &ID2D1RenderTarget, all: Rect, frost: Frost) -> Result<()> {
        let (hex, a) = self.theme.background;
        unsafe {
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            match frost {
                Some((picture, part)) => {
                    let to = rectf(all);
                    rt.DrawBitmap(picture, Some(&to), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&part));
                    rt.FillRectangle(&to, &self.solid(rt, hex, a)?);
                }
                None => rt.Clear(Some(&color(hex, a))),
            }
            if self.theme.style == Style::Frosted || (self.theme.style == Style::Clear && a > 0.0) {
                // Light catching the top edge of the glass.
                let edge = Rect { h: 1.0, ..all };
                rt.FillRectangle(&rectf(edge), &self.solid(rt, 0xFFFFFF, 0.28)?);
            }
        }
        Ok(())
    }

    pub fn paint_frame(&self, rt: &ID2D1RenderTarget, l: &Layout, look: Look, base: &ID2D1Bitmap, frost: Frost, live: &Live) -> Result<()> {
        let all = Rect::new(0.0, 0.0, l.width, l.height);
        self.paint_background(rt, all, frost)?;
        if self.theme.sculpted() {
            for r in &l.rows {
                self.fret(rt, Rect { h: (4.0 * l.scale).round(), ..*r })?;
            }
        }
        let fx = live.fx;
        let part = |to: Rect, from: Rect, a: f32| unsafe {
            let how = if to == from { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            rt.DrawBitmap(base, Some(&rectf(to)), a, how, Some(&rectf(from)));
        };
        if fx.leaving() {
            let t = fx.left();
            part(Rect { y: 30.0 * l.scale * t, ..all }, all, 1.0 - t);
            return Ok(());
        }
        let others = l.pad.iter().map(|p| p.panel).chain(l.grip.zip(l.resize).map(|(g, r)| Rect { w: g.w + r.w, ..g }));
        if fx.entering() {
            let reach = l.width.hypot(l.height);
            for r in l.keys.iter().map(|k| k.hit).chain(others) {
                let (cx, cy) = r.center();
                let t = fx.arrival(cx, cy, reach);
                if t <= 0.0 {
                    continue;
                }
                let size = 0.82 + 0.18 * t;
                let (w, h) = (r.w * size, r.h * size);
                let lift = (1.0 - t) * 26.0 * l.scale;
                part(Rect::new(cx - w / 2.0, cy - h / 2.0 + lift, w, h), r, t);
            }
            return Ok(());
        }

        // Keys that are not simply at rest are drawn here instead of copied.
        let covered = |k: &PlacedKey| live.strip.is_some() && k.zone == Zone::Bar && l.strip.contains(k.hit.center().0, k.hit.center().1);
        let moving: Vec<(usize, f32, Light)> = l
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| !covered(k))
            .filter_map(|(i, k)| {
                let press = fx.pressed().find(|(j, _)| *j == i).map_or(0.0, |(_, p)| p);
                let light = Self::light_for(k.key.action, l, live);
                (press != 0.0 || matches!(light, Light::Next | Light::Locked)).then_some((i, press, light))
            })
            .collect();
        if moving.is_empty() && live.strip.is_none() {
            part(all, all, 1.0);
        } else {
            for (i, k) in l.keys.iter().enumerate() {
                if !covered(k) && !moving.iter().any(|m| m.0 == i) {
                    part(k.hit, k.hit, 1.0);
                }
            }
            others.for_each(|r| part(r, r, 1.0));
            for (i, press, light) in moving {
                self.key(rt, l, &l.keys[i], look, light, press)?;
            }
        }
        if let Some(strip) = live.strip {
            self.strip(rt, l, strip)?;
        }
        if let Some(name) = live.caption.filter(|_| live.strip.is_none()) {
            // Names of songs can be long.
            let (room, size) = (l.caption.inset(8.0 * l.scale), 14.0 * l.scale);
            let most = (room.w / (size * 0.56)) as usize;
            if name.chars().count() <= most {
                self.write(rt, name, Font::Word, room, size, (self.theme.legend, 1.0))?;
            } else if most >= 8 {
                let short: String = name.chars().take(most - 1).collect();
                self.write(rt, &format!("{}\u{2026}", short.trim_end()), Font::Word, room, size, (self.theme.legend, 1.0))?;
            }
        }
        if let Some(p) = &l.pad {
            self.pad_live(rt, l, p, live)?;
        }
        self.ripples(rt, l, fx)?;
        live.popup.map_or(Ok(()), |p| self.popup(rt, p, l.scale))
    }

    /// Floats above everything else, with the chosen character filled.
    fn popup(&self, rt: &ID2D1RenderTarget, p: &Popup, s: f32) -> Result<()> {
        let t = &self.theme;
        let all = p.bounds();
        let radius = 16.0 * s;
        for (by, a) in [(5.0, 0.10), (3.0, 0.14), (1.0, 0.18)] {
            let shadow = Rect { y: all.y + 2.0 * s, ..all }.inset(-by * s);
            self.fill(rt, shadow, radius + by * s, (0x000000, a))?;
        }
        // Solid, also in the themes one can see through.
        let dark = t.letter & 0xFF00 > 0x8000;
        let sheet = (if dark { mix(t.background.0, t.letter, 0.14) } else { mix(t.background.0, 0xFFFFFF, 0.9) }, 1.0);
        self.fill(rt, all, radius, sheet)?;
        self.stroke(rt, all, radius, t.outline(), 1.0 * s)?;
        for (i, (c, r)) in p.cells.iter().enumerate() {
            let chosen = p.chosen == Some(i);
            let fill = t.accent_ink();
            if chosen {
                self.fill(rt, r.inset(5.0 * s), 12.0 * s, fill)?;
            }
            let hex = if chosen { t.on(fill) } else { t.on(sheet) };
            self.write(rt, c.encode_utf8(&mut [0; 4]), Font::Word, *r, 25.0 * s, (hex, 1.0))?;
        }
        Ok(())
    }

    fn pad_live(&self, rt: &ID2D1RenderTarget, l: &Layout, p: &Pad, live: &Live) -> Result<()> {
        for (left, down) in [(true, live.pad_left), (false, live.pad_right)] {
            if down {
                self.pad_button(rt, p, left, true, l.scale)?;
            }
        }
        if let Some((w, (part, y))) = p.wheel.as_ref().zip(live.wheel) {
            self.wheel_live(rt, w, part, y, l.scale)?;
        }
        let hex = mix(self.theme.accent, 0xFFFFFF, 0.25);
        unsafe {
            rt.PushAxisAlignedClip(&rectf(p.surface.inset(2.0 * l.scale)), D2D1_ANTIALIAS_MODE_ALIASED);
            for dot in &live.fx.trail {
                let r = (15.0 * (1.0 - dot.age) + 2.0) * l.scale;
                let e = D2D1_ELLIPSE { point: v(dot.x, dot.y), radiusX: r, radiusY: r };
                rt.FillEllipse(&e, &self.solid(rt, hex, step(0.28 * (1.0 - dot.age)))?);
            }
            for &(x, y) in live.contacts {
                self.glow(rt, x, y, 62.0 * l.scale, hex, 0.6)?;
            }
            rt.PopAxisAlignedClip();
        }
        Ok(())
    }

    /// Rings running outwards from where a key was hit.
    fn ripples(&self, rt: &ID2D1RenderTarget, l: &Layout, fx: &Fx) -> Result<()> {
        let hex = mix(self.theme.accent, 0xFFFFFF, 0.35);
        for r in &fx.ripples {
            let out = 1.0 - (1.0 - r.age).powi(2);
            let radius = (18.0 + 92.0 * out) * l.scale;
            let a = (1.0 - r.age).powi(2);
            let e = D2D1_ELLIPSE { point: v(r.x, r.y), radiusX: radius, radiusY: radius };
            unsafe {
                rt.FillEllipse(&e, &self.solid(rt, hex, step(0.10 * a * 4.0) / 4.0)?);
                rt.DrawEllipse(&e, &self.solid(rt, hex, step(0.5 * a))?, (1.0 + 2.0 * a) * l.scale, None);
            }
        }
        Ok(())
    }

    fn strip(&self, rt: &ID2D1RenderTarget, l: &Layout, strip: Strip) -> Result<()> {
        let (t, s) = (&self.theme, l.scale);
        for (i, word) in strip.words.iter().enumerate() {
            let r = l.strip.slice(i, strip.words.len());
            let pill = Rect::new(r.x + 4.0 * s, r.y + 6.0 * s, r.w - 8.0 * s, r.h - 11.0 * s);
            let marked = strip.marked == Some(i);
            let fill = if strip.pressed == Some(i) { t.pressed(t.special, 1.0) } else if marked { t.active() } else { (t.special.0, 0.0) };
            if fill.1 > 0.0 {
                unsafe { rt.FillRoundedRectangle(&rounded(pill, pill.h / 2.0), &self.solid(rt, fill.0, fill.1)?) };
            }
            let hex = if fill.1 > 0.0 { t.on(fill) } else { t.letter };
            let size = (18.0 * s).min(pill.w * 0.9 / (word.chars().count().max(1) as f32 * 0.56));
            self.write(rt, word, Font::Word, pill, size, (hex, 1.0))?;
            if i > 0 && !marked && strip.marked != Some(i - 1) {
                let line = Rect::new(r.x, r.y + r.h * 0.32, 1.0, r.h * 0.36);
                unsafe { rt.FillRectangle(&rectf(line), &self.solid(rt, t.legend, 0.4)?) };
            }
        }
        Ok(())
    }

    /// The small button that brings a hidden keyboard back.
    pub fn paint_pill(&self, rt: &ID2D1RenderTarget, w: f32, h: f32) -> Result<()> {
        let r = Rect::new(0.0, 0.0, w, h);
        let (hex, a) = self.theme.background;
        unsafe { rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        unsafe { rt.Clear(Some(&color(hex, a.max(0.45)))) };
        self.write(rt, "\u{E765}", Font::Icon, r, h * 0.44, (self.theme.letter, 1.0))
    }
}

