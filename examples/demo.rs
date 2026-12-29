//! Makes the animation in the README with the same code that draws the keyboard on screen.
//! Usage: cargo run --example demo -- <file.gif>

use bramble::bar::Bar;
use bramble::clips::{Body, Card, ClipPage, Clips, Picture, Pixels};
use bramble::hold::{Popup, others};
use bramble::layout::{Action, Control, Layout, Mode, Playing, Rect, TOOLS, WheelPart, Zone, window_size};
use bramble::mods::Mods;
use bramble::motion::{Fx, Motion};
use bramble::render::{ClipView, Live, Look, Painter, Strip};
use bramble::settings::{Item, Settings};
use bramble::theme::{ACCENTS, Style, Theme, ThemeId};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{Result, w};
use windows_numerics::Vector2;

#[path = "shared/hills.rs"]
mod hills;

const W: usize = 960;
const H: usize = 600;
/// The tablet's screen is 1600 wide at 125 %.
const SCALE: f32 = 1.25 * 0.6;
const STEP_MS: f64 = 80.0;
const DESK: u32 = 0x101217;
const PAPER: u32 = 0x1D2026;
const INK: u32 = 0xE8EAED;
const FAINT: u32 = 0x9AA0A6;
const BLUE: u32 = 0x8AB4F8;

fn color(hex: u32, a: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| (hex >> shift & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a }
}
fn rectf(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

// ---- GIF -------------------------------------------------------------------

/// Only what changed goes into each picture, with colors of its own.
struct Gif {
    out: Vec<u8>,
    before: Vec<u32>,
    /// The last picture is written once it is known how long it stays.
    waiting: Option<(Vec<u8>, usize, u16)>,
    codes: Vec<u32>,
    round: u32,
}

impl Gif {
    fn new() -> Self {
        let mut out = b"GIF89a".to_vec();
        out.extend((W as u16).to_le_bytes());
        out.extend((H as u16).to_le_bytes());
        out.extend([0x70, 0, 0]);
        out.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\0\0\0"); // forever
        Self { out, before: vec![u32::MAX; W * H], waiting: None, codes: vec![0; 4096 * 256], round: 0 }
    }

    fn add(&mut self, now: &[u32], delay: u16) {
        let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0, 0);
        for (y, (a, b)) in now.chunks_exact(W).zip(self.before.chunks_exact(W)).enumerate() {
            if a != b {
                (y0, y1) = (y0.min(y), y + 1);
                x0 = x0.min(a.iter().zip(b).position(|(p, q)| p != q).unwrap());
                x1 = x1.max(a.iter().zip(b).rposition(|(p, q)| p != q).unwrap() + 1);
            }
        }
        if x0 >= x1 {
            if let Some((_, _, wait)) = &mut self.waiting {
                *wait += delay;
            }
            return;
        }
        self.flush();
        let mut counts: HashMap<u32, u32> = HashMap::new();
        for y in y0..y1 {
            for i in y * W + x0..y * W + x1 {
                if now[i] != self.before[i] {
                    *counts.entry(now[i]).or_default() += 1;
                }
            }
        }
        let (palette, index) = reduce(counts);
        const CLEAR: u8 = 255;
        let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
        let mut last = (u32::MAX, 0);
        for y in y0..y1 {
            for i in y * W + x0..y * W + x1 {
                pixels.push(if now[i] == self.before[i] {
                    CLEAR
                } else {
                    if last.0 != now[i] {
                        last = (now[i], index[&now[i]]);
                    }
                    last.1
                });
            }
        }
        let mut part = vec![0x21, 0xF9, 4, 0x05, 0, 0, CLEAR, 0, 0x2C];
        for v in [x0, y0, x1 - x0, y1 - y0] {
            part.extend((v as u16).to_le_bytes());
        }
        part.push(0x87);
        for i in 0..256 {
            let c = palette.get(i).copied().unwrap_or(0);
            part.extend([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
        part.push(8);
        for block in self.pack(&pixels).chunks(255) {
            part.push(block.len() as u8);
            part.extend(block);
        }
        part.push(0);
        self.before.copy_from_slice(now);
        self.waiting = Some((part, 4, delay));
    }

    fn flush(&mut self) {
        if let Some((mut part, at, delay)) = self.waiting.take() {
            part[at..at + 2].copy_from_slice(&delay.to_le_bytes());
            self.out.extend(part);
        }
    }

    /// LZW as in the GIF standard, for 256 colors.
    fn pack(&mut self, pixels: &[u8]) -> Vec<u8> {
        let (mut out, mut hold, mut held) = (Vec::new(), 0u32, 0);
        let mut put = |code: u32, size: u32| {
            hold |= code << held;
            held += size;
            while held >= 8 {
                out.push(hold as u8);
                hold >>= 8;
                held -= 8;
            }
        };
        let (mut size, mut next) = (9, 258);
        self.round += 1;
        put(256, size);
        let mut code = pixels[0] as u32;
        for &p in &pixels[1..] {
            let slot = &mut self.codes[(code as usize) << 8 | p as usize];
            // An entry only counts if it is from this round.
            if *slot >> 12 == self.round {
                code = *slot & 0xFFF;
                continue;
            }
            put(code, size);
            if next == 4096 {
                put(256, size);
                (size, next) = (9, 258);
                self.round += 1;
            } else {
                *slot = self.round << 12 | next;
                if next == 1 << size {
                    size += 1;
                }
                next += 1;
            }
            code = p as u32;
        }
        put(code, size);
        put(257, size);
        put(0, 7);
        out
    }
}

/// At most 255 colors that stand for all of these, and which one stands for each.
fn reduce(counts: HashMap<u32, u32>) -> (Vec<u32>, HashMap<u32, u8>) {
    let part = |c: u32, i: usize| (c >> (16 - 8 * i) & 0xFF) as i32;
    let spread = |b: &[(u32, u32)]| {
        (0..3).map(|i| {
            let (low, high) = b.iter().fold((255, 0), |(l, h), (c, _)| (l.min(part(*c, i)), h.max(part(*c, i))));
            (high - low, i)
        }).max().unwrap()
    };
    let mut boxes = vec![counts.into_iter().collect::<Vec<_>>()];
    let mut spreads = vec![spread(&boxes[0])];
    while boxes.len() < 255 {
        let Some((at, _)) = spreads.iter().enumerate().filter(|(_, s)| s.0 > 0).max_by_key(|(i, s)| s.0 as u64 * (boxes[*i].len() as u64)) else { break };
        let mut all = std::mem::take(&mut boxes[at]);
        let channel = spreads[at].1;
        all.sort_unstable_by_key(|(c, _)| part(*c, channel));
        let (low, high) = (part(all[0].0, channel), part(all[all.len() - 1].0, channel));
        let cut = all.partition_point(|(c, _)| part(*c, channel) <= (low + high) / 2).clamp(1, all.len() - 1);
        let rest = all.split_off(cut);
        (spreads[at], boxes[at]) = (spread(&all), all);
        spreads.push(spread(&rest));
        boxes.push(rest);
    }
    let mut index = HashMap::new();
    let palette = boxes.iter().enumerate().map(|(n, b)| {
        let total: u64 = b.iter().map(|(_, k)| *k as u64).sum();
        let mean = |i| (b.iter().map(|(c, k)| part(*c, i) as u64 * *k as u64).sum::<u64>() / total.max(1)) as u32;
        index.extend(b.iter().map(|(c, _)| (*c, n as u8)));
        mean(0) << 16 | mean(1) << 8 | mean(2)
    }).collect();
    (palette, index)
}

// ---- the stage -------------------------------------------------------------

/// What is above the keyboard.
enum App {
    Note,
    /// A long page and how far it is scrolled.
    Reader(f32),
}

struct Stage {
    rt: ID2D1RenderTarget,
    bitmap: IWICBitmap,
    fonts: [IDWriteTextFormat; 2],
    painter: Painter,
    gif: Gif,
    now: f64,
    s: Settings,
    l: Layout,
    /// Where the keyboard is.
    at: (f32, f32),
    fx: Fx,
    app: App,
    title: &'static str,
    text: String,
    words: Vec<String>,
    popup: Option<Popup>,
    clips: Clips,
    page: Option<ClipPage>,
    wheel: Option<(WheelPart, f32)>,
    contacts: Vec<(f32, f32)>,
    /// On the keyboard, and whether they touch it.
    fingers: Vec<(f32, f32)>,
    pointer: Option<(f32, f32)>,
    song: Option<&'static str>,
}

impl Stage {
    fn new() -> Result<Self> {
        unsafe {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bitmap = wic.CreateBitmap(W as u32, H as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let painter = Painter::new(Theme::new(ThemeId::Modern, ACCENTS[0]))?;
            let props = D2D1_RENDER_TARGET_PROPERTIES { dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let rt = painter.factory().CreateWicBitmapRenderTarget(&bitmap, &props)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = |size: f32, weight| write.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"));
            let fonts = [font(25.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?, font(23.0, DWRITE_FONT_WEIGHT_NORMAL)?];
            fonts[0].SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let s = Settings::default();
            let l = Layout::new(&s, false, W as f32, 306.0, W as f32, SCALE);
            let mut stage = Self {
                rt, bitmap, fonts, painter, gif: Gif::new(), now: 0.0, s, l, at: (0.0, 0.0), fx: Fx::new(Motion::Lively), app: App::Note, title: "",
                text: String::new(), words: vec![], popup: None, clips: Clips::default(), page: None, wheel: None, contacts: vec![], fingers: vec![],
                pointer: None, song: None,
            };
            stage.arrange();
            Ok(stage)
        }
    }

    /// Lays the keyboard out again after a change of the settings.
    fn arrange(&mut self) {
        let (w, h) = window_size(&self.s, W as i32, (W as f32 * 1.6) as i32, SCALE);
        self.l = Layout::new(&self.s, false, w as f32, h as f32, W as f32, SCALE);
        let gap = if self.s.mode == Mode::Mini { 14.0 } else { 0.0 };
        self.at = (W as f32 - w as f32 - gap, H as f32 - h as f32 - gap);
        self.painter.use_settings(&self.s, &[]);
        self.fx.clear();
    }

    fn write(&self, text: &str, font: usize, r: Rect, hex: u32) -> Result<()> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let brush = self.rt.CreateSolidColorBrush(&color(hex, 1.0), None)?;
            self.rt.DrawText(&text, &self.fonts[font], &rectf(r), &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
        Ok(())
    }

    fn fill(&self, r: Rect, radius: f32, hex: u32, a: f32) -> Result<()> {
        unsafe {
            let brush = self.rt.CreateSolidColorBrush(&color(hex, a), None)?;
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rectf(r), radiusX: radius, radiusY: radius }, &brush);
        }
        Ok(())
    }

    fn draw_app(&self) -> Result<()> {
        self.write(self.title, 0, Rect::new(0.0, 14.0, W as f32, 40.0), BLUE)?;
        let paper = Rect::new(70.0, 62.0, W as f32 - 140.0, H as f32);
        self.fill(paper, 14.0, PAPER, 1.0)?;
        match self.app {
            App::Note => {
                let blink = if (self.now / 480.0) as i64 % 2 == 0 { "|" } else { "" };
                self.write(&format!("{}{blink}", self.text), 1, Rect::new(98.0, 82.0, W as f32 - 196.0, 200.0), INK)?;
            }
            App::Reader(down) => unsafe {
                self.rt.PushAxisAlignedClip(&rectf(paper), D2D1_ANTIALIAS_MODE_ALIASED);
                for part in 0..12 {
                    let y = 84.0 + part as f32 * 170.0 - down;
                    self.write(&format!("Chapter {}", part + 1), 1, Rect::new(98.0, y, 400.0, 34.0), INK)?;
                    for (i, wide) in [690.0, 730.0, 655.0, 710.0, 420.0].into_iter().enumerate() {
                        self.fill(Rect::new(98.0, y + 42.0 + i as f32 * 21.0, wide - (part * 37 % 60) as f32, 9.0), 4.5, FAINT, 0.45)?;
                    }
                }
                self.rt.PopAxisAlignedClip();
            },
        }
        if let Some((x, y)) = self.pointer {
            unsafe {
                let factory = self.painter.factory();
                for (grow, hex) in [(2.0, 0x000000), (0.0, 0xFFFFFF)] {
                    let shape = factory.CreatePathGeometry()?;
                    let sink = shape.Open()?;
                    let at = |dx: f32, dy: f32| Vector2 { X: x + dx, Y: y + dy };
                    sink.BeginFigure(at(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
                    for (dx, dy) in [(0.0, 22.0), (5.0, 17.0), (8.5, 25.0), (12.0, 23.5), (8.6, 15.8), (15.5, 15.6)] {
                        sink.AddLine(at(dx, dy));
                    }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    let brush = self.rt.CreateSolidColorBrush(&color(hex, 1.0), None)?;
                    if grow > 0.0 {
                        self.rt.DrawGeometry(&shape, &brush, grow * 1.6, None);
                    } else {
                        self.rt.FillGeometry(&shape, &brush, None);
                    }
                }
            }
        }
        Ok(())
    }

    /// Something colorful for the themes one can see through.
    fn backdrop(&self, r: Rect) -> Result<()> {
        unsafe {
            for (x, y, radius, hex) in [(0.12, 0.9, 0.55, 0x1D6FE0), (0.5, 0.0, 0.5, 0x8A4FD0), (0.88, 0.8, 0.5, 0xE0605A)] {
                let center = Vector2 { X: r.x + r.w * x, Y: r.y + r.h * y };
                let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: color(hex, 0.9) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(hex, 0.0) }];
                let stops = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center, gradientOriginOffset: Vector2::default(), radiusX: radius * r.w, radiusY: radius * r.w * 0.6 };
                let brush = self.rt.CreateRadialGradientBrush(&props, None, &stops)?;
                self.rt.FillRectangle(&rectf(r), &brush);
            }
        }
        Ok(())
    }

    fn shot(&mut self) -> Result<()> {
        self.now += STEP_MS;
        for i in 1..=4 {
            self.fx.advance(self.now - STEP_MS + STEP_MS / 4.0 * i as f64);
        }
        let mods = Mods::default();
        let live = Live {
            fx: &self.fx,
            mods: &mods,
            caps: false,
            select: false,
            clips: self.page.is_some(),
            commands: false,
            contacts: &self.contacts,
            pad_left: false,
            pad_right: false,
            strip: (!self.words.is_empty()).then(|| Strip { words: &self.words, marked: None, pressed: None }),
            popup: self.popup.as_ref(),
            wheel: self.wheel,
            caption: self.song,
        };
        let mut pixels = vec![0u32; W * H];
        unsafe {
            let layer = |size: Option<&D2D_SIZE_F>| self.rt.CreateCompatibleRenderTarget(size.map(|s| s as *const _), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE);
            let size = D2D_SIZE_F { width: self.l.width, height: self.l.height };
            let base = layer(Some(&size))?;
            base.BeginDraw();
            self.painter.paint_base(&base, &self.l, Look::default())?;
            base.EndDraw(None, None)?;
            let keys = layer(Some(&size))?;
            keys.BeginDraw();
            self.painter.paint_frame(&keys, &self.l, Look::default(), &base.GetBitmap()?, None, &live)?;
            if let Some(page) = &self.page {
                self.painter.paint_clips(&keys, &ClipView { page, clips: &self.clips, pressed: None, large: None, typing: false, on: true })?;
            }
            keys.EndDraw(None, None)?;

            self.rt.BeginDraw();
            self.rt.Clear(Some(&color(DESK, 1.0)));
            self.draw_app()?;
            let r = Rect::new(self.at.0, self.at.1, self.l.width, self.l.height);
            if self.painter.theme.style.glassy() {
                self.fill(r, 0.0, DESK, 1.0)?;
                match self.painter.theme.style {
                    Style::Clear => hills::hills(&self.rt, self.painter.factory(), r)?,
                    _ => self.backdrop(r)?,
                }
            }
            let brush = self.rt.CreateBitmapBrush(&keys.GetBitmap()?, None, None)?;
            brush.SetTransform(&windows_numerics::Matrix3x2::translation(r.x, r.y));
            let radius = if self.s.mode == Mode::Mini { 12.0 } else { 0.0 };
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rectf(r), radiusX: radius, radiusY: radius }, &brush);
            for (x, y) in &self.fingers {
                let spot = |d: f32| Rect::new(r.x + x - d / 2.0, r.y + y - d / 2.0, d, d);
                self.fill(spot(44.0), 22.0, 0x000000, 0.25)?;
                self.fill(spot(40.0), 20.0, 0xFFFFFF, 0.55)?;
            }
            self.rt.EndDraw(None, None)?;
            let bytes = std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), W * H * 4);
            self.bitmap.CopyPixels(std::ptr::null(), W as u32 * 4, bytes)?;
        }
        pixels.iter_mut().for_each(|p| *p &= 0xFF_FFFF);
        self.gif.add(&pixels, (STEP_MS / 10.0) as u16);
        Ok(())
    }

    fn wait(&mut self, shots: usize) -> Result<()> {
        (0..shots).try_for_each(|_| self.shot())
    }

    fn scene(&mut self, title: &'static str) -> Result<()> {
        self.title = title;
        self.wait(7)
    }

    fn key(&self, label: &str) -> usize {
        let is = |k: &&bramble::layout::PlacedKey| match label {
            " " => k.key.char().is_none() && k.key.label.is_empty() && k.zone == Zone::Keys,
            _ => k.key.name == label || (k.zone == Zone::Keys && k.key.label == label),
        };
        let k = self.l.keys.iter().find(is).unwrap_or_else(|| panic!("no key {label:?}"));
        self.l.keys.iter().position(|x| std::ptr::eq(x, k)).unwrap()
    }

    fn down(&mut self, i: usize) {
        let (x, y) = self.l.keys[i].face.center();
        self.fingers = vec![(x, y + 6.0)];
        self.fx.press(i, x, y, self.now);
    }

    /// Puts a finger on a key for a moment.
    fn tap(&mut self, label: &str) -> Result<()> {
        let i = self.key(label);
        self.down(i);
        self.wait(2)?;
        self.fx.release(i, self.now);
        self.fingers.clear();
        Ok(())
    }

    fn type_in(&mut self, text: &str) -> Result<()> {
        for c in text.chars() {
            let i = self.key(&c.to_string());
            self.down(i);
            self.text.push(c);
            self.shot()?;
            self.fx.release(i, self.now);
            self.shot()?;
            self.fingers.clear();
        }
        Ok(())
    }

    fn press(&mut self, c: Control) -> Result<()> {
        let i = self.l.keys.iter().position(|k| k.key.action == Action::Control(c)).unwrap();
        let (x, y) = self.l.keys[i].face.center();
        // The finger is seen before anything happens.
        self.fingers = vec![(x, y)];
        self.wait(3)?;
        self.fx.press(i, x, y, self.now);
        self.wait(2)?;
        self.fx.release(i, self.now);
        self.fingers.clear();
        Ok(())
    }
}

fn picture() -> Body {
    let (width, height) = (240u32, 150u32);
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
            let hill = 0.62 + 0.10 * (u * 7.0).sin() + 0.05 * (u * 17.0).cos();
            let sun = ((u - 0.7).powi(2) * 2.56 + (v - 0.35).powi(2)).sqrt() < 0.12;
            let (r, g, b) = match () {
                _ if v > hill => (38.0, 88.0, 80.0),
                _ if sun => (255.0, 226.0, 150.0),
                _ => (90.0 + 160.0 * v, 80.0 + 90.0 * v, 150.0 - 30.0 * v),
            };
            data.extend([b as u8, g as u8, r as u8, 255]);
        }
    }
    let small = Pixels { width, height, data }.into();
    Body::Picture(Picture { png: vec![1].into(), width: 2560, height: 1600, small })
}

fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let file = std::env::args().nth(1).unwrap_or("bramble.gif".into());
    let mut p = Stage::new()?;
    let list = |words: [&str; 3]| words.map(String::from).to_vec();

    p.scene("Suggestions while you type")?;
    p.type_in("hello from my ")?;
    for (c, words) in [("t", ["t", "the", "to"]), ("a", ["ta", "take", "table"]), ("b", ["tab", "table", "tablet"])] {
        p.type_in(c)?;
        p.words = list(words);
    }
    p.wait(3)?;
    let (x, y) = p.l.strip.slice(2, 3).center();
    p.fingers = vec![(x, y)];
    p.wait(3)?;
    p.text = "hello from my tablet ".into();
    p.fingers.clear();
    p.words.clear();
    p.wait(6)?;

    p.scene("Hold a key for its other characters")?;
    p.type_in("cr")?;
    let e = p.key("e");
    p.down(e);
    p.text.push('e');
    p.wait(5)?;
    let face = p.l.keys[e].face;
    p.popup = Some(Popup::new(&others(&p.l.keys[e].key, false, false), face, p.l.width, SCALE));
    p.wait(4)?;
    let to = p.popup.as_ref().unwrap().cells[1].1.center().0;
    for i in 1..=4 {
        let (x, y) = (face.center().0 + (to - face.center().0) * i as f32 / 4.0, face.center().1 + 6.0);
        p.fingers = vec![(x, y)];
        p.popup.as_mut().unwrap().slide(x, y);
        p.shot()?;
    }
    p.wait(5)?;
    p.popup = None;
    p.fx.release(e, p.now);
    p.fingers.clear();
    p.text.pop();
    p.text.push('è');
    p.type_in("me")?;
    p.wait(6)?;

    p.app = App::Reader(0.0);
    p.pointer = Some((300.0, 190.0));
    p.scene("A precise trackpad beside the keys")?;
    let pad = p.l.pad.unwrap();
    let (cx, cy) = pad.surface.center();
    for i in 0..=16 {
        let t = i as f32 / 16.0;
        let (x, y) = (cx - 60.0 + 130.0 * t, cy + 40.0 * (t * 5.0).sin());
        p.fx.trace(x, y, p.now);
        p.contacts = vec![(x, y)];
        p.fingers = vec![(x, y)];
        p.pointer = Some((300.0 + 340.0 * t, 190.0 + 60.0 * (t * 5.0).sin()));
        p.shot()?;
    }
    p.contacts.clear();
    p.fingers.clear();
    p.scene("Scroll with one thumb while you hold the tablet")?;
    let wheel = pad.wheel.unwrap();
    let (x, y0) = (wheel.face.center().0, wheel.face.y + wheel.face.h * 0.3);
    let mut down = 0.0;
    for i in 0..=14 {
        let y = y0 + wheel.face.h * 0.42 * i as f32 / 14.0;
        (p.wheel, p.fingers) = (Some((WheelPart::Track, y)), vec![(x + 8.0, y)]);
        down += 32.0;
        p.app = App::Reader(down);
        p.shot()?;
    }
    (p.wheel, p.fingers) = (None, vec![]);
    for i in 0..10 {
        down += 26.0 * (1.0 - i as f32 / 10.0);
        p.app = App::Reader(down);
        p.shot()?;
    }
    p.pointer = None;

    p.app = App::Note;
    p.text = "Log in to the server:\n".into();
    for text in ["The meeting moved to 15:00, same room.", "https://github.com/Kintoyyy/bramble"] {
        p.clips.add(Body::Text(text.into()), 50);
    }
    p.clips.add(picture(), 50);
    p.clips.add(Body::Text("ssh deploy@web-1.example.com -p 2222".into()), 50);
    p.scene("The clipboard opens in the trackpad's place")?;
    p.press(Control::Clipboard)?;
    p.s.clips = true;
    p.arrange();
    p.page = Some(ClipPage::new(&p.clips, p.l.side.unwrap(), SCALE));
    p.wait(11)?;
    let (x, y) = Card::content(p.page.as_ref().unwrap().cards[0].at, SCALE).center();
    p.fingers = vec![(x, y)];
    p.wait(4)?;
    p.text += "ssh deploy@web-1.example.com -p 2222";
    p.s.clips = false;
    p.page = None;
    p.fingers.clear();
    p.arrange();
    p.wait(9)?;

    p.scene("Split, with the keys near your thumbs")?;
    p.press(Control::Mode(Mode::Split))?;
    p.s.mode = Mode::Split;
    p.arrange();
    let (w, h) = (p.l.width, p.l.height);
    p.fx.enter(w / 2.0, h, p.now);
    p.wait(8)?;
    p.text = "both thumbs ".into();
    p.wait(2)?;
    p.type_in("reach all")?;
    p.wait(4)?;

    p.scene("Or small and floating")?;
    p.press(Control::Mode(Mode::Mini))?;
    p.s.mode = Mode::Mini;
    p.arrange();
    let (w, h) = (p.l.width, p.l.height);
    p.fx.enter(w / 2.0, h, p.now);
    p.wait(14)?;

    p.s.mode = Mode::Full;
    p.s.media = Playing::Yes;
    // As someone might arrange it, which leaves room for the name of the song.
    p.s.bar = Bar { left: Bar::read("select,copy,paste,clipboard,save,find"), right: Bar::read("full,split,mini,settings,hide") };
    p.song = Some("Night Drive \u{2013} The Lanterns");
    p.arrange();
    p.text = "Your own buttons, and music controls while something plays".into();
    p.scene("An action bar you can arrange")?;
    p.wait(8)?;
    p.tap("Pause")?;
    p.s.media = Playing::Paused;
    p.arrange();
    p.wait(9)?;
    assert!(TOOLS.iter().any(|t| t.0 == "save"));

    (p.s.media, p.s.bar, p.song) = (Playing::Nothing, Bar::default(), None);
    p.text = "Modern, Light, Glass, Clear, BlackBerry, Onyx, Midnight, Ocean, Forest, Terminal, Sunset, Aurora, Ice, Sakura, Sand, and your own".into();
    p.title = "15 themes";
    use ThemeId::*;
    for id in [Light, Glass, Midnight, Forest, Terminal, Sunset, Aurora, Sakura, BlackBerry, Modern] {
        p.s = p.s.clone().with(Item::Theme, ThemeId::ALL.iter().position(|t| *t == id).unwrap() as i32);
        p.arrange();
        p.wait(6)?;
    }
    p.wait(6)?;

    p.gif.flush();
    p.gif.out.push(0x3B);
    println!("{:.1} s, {} KB", p.now / 1000.0, p.gif.out.len() / 1024);
    std::fs::write(file, &p.gif.out).expect("write the animation");
    Ok(())
}
