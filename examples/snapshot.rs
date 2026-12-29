//! Renders the keyboard to PNG files without opening a window.
//! Usage: cargo run --example snapshot -- <output folder>

use bramble::layout::{Layout, Mode, Rect, window_size};
use bramble::mods::Mods;
use bramble::motion::{Fx, Motion};
use bramble::panel::Panel;
use bramble::render::{Live, Look, Painter, Strip};
use bramble::settings::{Item, Settings, Tab};
use bramble::theme::{Style, Theme, ThemeId};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Interface, Result};
use windows_numerics::Vector2;

const SCALE: f32 = 1.25;

/// A soft stand-in for blurred wallpaper, so the Glass theme has something behind it.
fn backdrop(rt: &ID2D1RenderTarget, w: f32, h: f32) -> Result<()> {
    let c = |r, g, b, a| D2D1_COLOR_F { r, g, b, a };
    unsafe {
        rt.Clear(Some(&c(0.05, 0.10, 0.24, 1.0)));
        for (x, y, radius, tint) in [
            (0.12, 0.9, 0.50, c(0.10, 0.45, 0.95, 0.9)),
            (0.48, 0.1, 0.40, c(0.45, 0.25, 0.85, 0.8)),
            (0.86, 0.8, 0.45, c(0.95, 0.40, 0.55, 0.75)),
        ] {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: tint },
                D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { a: 0.0, ..tint } },
            ];
            let stops = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 { X: x * w, Y: y * h },
                gradientOriginOffset: Vector2::default(),
                radiusX: radius * w,
                radiusY: radius * w * 0.6,
            };
            let brush = rt.CreateRadialGradientBrush(&props, None, &stops)?;
            rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h }, &brush);
        }
    }
    Ok(())
}

enum Page<'a> {
    Keys(&'a Layout, Look, Live<'a>),
    Settings(&'a Panel, &'a Settings),
}

fn save(painter: &Painter, path: &str, (w, h): (i32, i32), page: Page) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (w, h) = (w as u32, h as u32);
        let bitmap = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES { dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let rt = painter.factory().CreateWicBitmapRenderTarget(&bitmap, &props)?;
        painter.forget_brushes();
        let layer = || rt.CreateCompatibleRenderTarget(None, None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE);
        let window = layer()?;
        match page {
            Page::Keys(l, look, live) => {
                let base = layer()?;
                base.BeginDraw();
                painter.paint_base(&base, l, look)?;
                base.EndDraw(None, None)?;
                window.BeginDraw();
                painter.paint_frame(&window, l, look, &base.GetBitmap()?, None, &live)?;
            }
            Page::Settings(p, s) => {
                window.BeginDraw();
                painter.paint_background(&window, Rect::new(0.0, 0.0, w as f32, h as f32), None)?;
                painter.paint_panel(&window, p, s, None, None)?;
            }
        }
        window.EndDraw(None, None)?;
        let picture = layer()?;
        picture.BeginDraw();
        if matches!(painter.theme.style, Style::Frosted | Style::Clear) {
            backdrop(&picture, w as f32, h as f32)?;
        }
        picture.DrawBitmap(&window.GetBitmap()?, None, 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
        picture.EndDraw(None, None)?;
        // Rounded corners, see-through outside, so it sits well on a light or a dark page.
        let brush = rt.CreateBitmapBrush(&picture.GetBitmap()?, None, None)?;
        let all = D2D_RECT_F { left: 0.0, top: 0.0, right: w as f32, bottom: h as f32 };
        rt.BeginDraw();
        rt.Clear(None);
        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: all, radiusX: 20.0, radiusY: 20.0 }, &brush);
        rt.EndDraw(None, None)?;

        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.unwrap();
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        frame.WriteSource(&bitmap.cast::<IWICBitmapSource>()?, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let portrait = (1600, 2560);
    let mut painter = Painter::new(Theme::new(ThemeId::Modern, 0x4C8DFF))?;

    let still = Fx::new(Motion::Off);
    let idle = Mods::default();
    fn calm<'a>(fx: &'a Fx, mods: &'a Mods) -> Live<'a> {
        Live { fx, mods, caps: false, select: false, contacts: &[], pad_left: false, pad_right: false, strip: None, caption: None }
    }
    for (i, theme) in ThemeId::ALL.into_iter().enumerate() {
        let base = Settings::default().with(Item::Theme, i);
        painter.use_settings(&base);
        let name = theme.name().to_lowercase();
        let picture = |file: &str, s: Settings, screen: (i32, i32), nav: bool| {
            let size = window_size(&s, screen.0, screen.1, SCALE);
            let l = Layout::new(&s, nav, size.0 as f32, size.1 as f32, SCALE);
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Keys(&l, Look::default(), calm(&still, &idle)))
        };
        picture("full", base, portrait, false)?;
        picture("landscape", base.with(Item::FunctionRow, 1), (2560, 1600), false)?;
        picture("navigate", base, portrait, true)?;
        picture("split", Settings { mode: Mode::Split, ..base }, portrait, false)?;
        picture("mini", Settings { mode: Mode::Mini, ..base }, portrait, false)?;
        picture("trackpad-below", base.with(Item::Place, 2), portrait, false)?;

        // In use: typing with suggestions, a key going down, a finger on the pad.
        let size = window_size(&base, portrait.0, portrait.1, SCALE);
        let l = Layout::new(&base, false, size.0 as f32, size.1 as f32, SCALE);
        let mut fx = Fx::new(Motion::Lively);
        let last = l.keys.iter().position(|k| k.key.label == "s").unwrap();
        let (x, y) = l.keys[last].face.center();
        let (px, py) = l.pad.unwrap().surface.center();
        fx.press(last, x, y, 0.0);
        for t in 0..12 {
            fx.trace(px - 110.0 + t as f32 * 12.0, py + 40.0 - t as f32 * 5.0, t as f64 * 8.0);
        }
        fx.advance(120.0);
        let words = ["g;ass", "glass", "grass"].map(String::from);
        let live = Live {
            contacts: &[(px + 22.0, py - 15.0)],
            strip: Some(Strip { words: &words, marked: Some(1), pressed: None }),
            ..calm(&fx, &idle)
        };
        save(&painter, &format!("{out}\\{name}-typing.png"), size, Page::Keys(&l, Look::default(), live))?;

        for tab in Tab::ALL {
            let p = Panel::new(tab, size.0 as f32, size.1 as f32, SCALE);
            let file = tab.title().to_lowercase();
            save(&painter, &format!("{out}\\{name}-settings-{file}.png"), size, Page::Settings(&p, &base))?;
        }
    }
    Ok(())
}
