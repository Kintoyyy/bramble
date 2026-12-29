//! Measures how long redrawing takes on this GPU: everything, a key press, and the entrance.
use bramble::layout::{Layout, window_size};
use bramble::mods::Mods;
use bramble::motion::{Fx, Motion};
use bramble::render::{Live, Look, Painter};
use bramble::settings::{Item, Settings};
use bramble::theme::{ACCENTS, Theme, ThemeId};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

fn main() -> Result<()> {
    unsafe {
        let s = Settings::default();
        let (w, h) = window_size(&s, 1600, 2560, 1.25);
        let hwnd = CreateWindowExW(Default::default(), w!("STATIC"), w!(""), WS_POPUP, 0, 0, w, h, None, None, None, None)?;
        let mut p = Painter::new(Theme::new(ThemeId::Modern, ACCENTS[0]))?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let win = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U { width: w as u32, height: h as u32 },
            presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
        };
        let rt = p.factory().CreateHwndRenderTarget(&props, &win)?;
        let l = Layout::new(&s, false, w as f32, h as f32, 1600.0, 1.25);
        let mods = Mods::default();
        for (i, theme) in ThemeId::ALL.into_iter().enumerate() {
            p.use_settings(&s.clone().with(Item::Theme, i as i32), &[]);
            let mut full = Vec::new();
            let mut base = None;
            for i in 0..5 {
                let t = Instant::now();
                let off = rt.CreateCompatibleRenderTarget(None, None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
                off.BeginDraw();
                p.paint_base(&off, &l, Look { fn_on: i % 2 == 1, ..Look::default() })?;
                off.EndDraw(None, None)?;
                full.push(t.elapsed().as_secs_f32() * 1000.0);
                base = Some(off.GetBitmap()?);
            }
            let base = base.unwrap();
            let frames = |fx: &mut Fx, from: f64| -> Result<(f32, f32)> {
                let mut each = Vec::new();
                for i in 0..40 {
                    fx.advance(from + i as f64 * 8.0);
                    let t = Instant::now();
                    rt.BeginDraw();
                    let live = Live { fx, mods: &mods, caps: false, select: false, clips: false, commands: false, contacts: &[], pad_left: false, pad_right: false, strip: None, popup: None, wheel: None, caption: None };
                    p.paint_frame(&rt, &l, Look::default(), &base, None, &live)?;
                    rt.EndDraw(None, None)?;
                    each.push(t.elapsed().as_secs_f32() * 1000.0);
                }
                each.sort_by(f32::total_cmp);
                Ok((each[20], each[37]))
            };
            let mut fx = Fx::new(Motion::Lively);
            for k in [20, 25, 30, 35] {
                fx.press(k, 500.0, 200.0, 0.0);
            }
            let press = frames(&mut fx, 0.0)?;
            fx.enter(800.0, 500.0, 1000.0);
            let enter = frames(&mut fx, 1000.0)?;
            println!(
                "{:<11} full {:?} ms | 4 keys at once {:.1} (worst {:.1}) ms | entrance {:.1} (worst {:.1}) ms",
                theme.name(), full.iter().map(|x| x.round()).collect::<Vec<_>>(), press.0, press.1, enter.0, enter.1
            );
        }
    }
    Ok(())
}
