//! A made-up wallpaper of plain colours, for pictures of themes that let the desktop show.
//! `docs/images/wallpaper.svg` is the same scene.

use bramble::layout::Rect;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Result;
use windows_numerics::Vector2;

/// How far down each layer begins, how rough it is, how often it goes up and down, where in
/// that it starts, and its colour.
const LAYERS: [(f32, f32, f32, f32, u32); 5] = [
    (0.36, 0.13, 5.0, 0.4, 0x5C7FA3),
    (0.50, 0.12, 6.5, 2.1, 0x426989),
    (0.64, 0.09, 4.2, 4.0, 0x2C556B),
    (0.76, 0.07, 5.6, 1.2, 0x1E4250),
    (0.88, 0.05, 7.4, 3.3, 0x132F39),
];

fn ink(hex: u32) -> D2D1_COLOR_F {
    let c = |s: u32| ((hex >> s) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a: 1.0 }
}

pub fn hills(rt: &ID2D1RenderTarget, factory: &ID2D1Factory, r: Rect) -> Result<()> {
    let at = |u: f32, v: f32| Vector2 { X: r.x + r.w * u, Y: r.y + r.h * v };
    unsafe {
        let all = D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        rt.FillRectangle(&all, &rt.CreateSolidColorBrush(&ink(0x7F9FBC), None)?);
        let size = r.h * 0.11;
        let sun = D2D1_ELLIPSE { point: at(0.72, 0.25), radiusX: size, radiusY: size };
        rt.FillEllipse(&sun, &rt.CreateSolidColorBrush(&ink(0xF4D9A8), None)?);
        for (down, rough, often, start, hex) in LAYERS {
            let shape = factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(at(0.0, 1.0), D2D1_FIGURE_BEGIN_FILLED);
            for i in 0..=160 {
                let u = i as f32 / 160.0;
                let wave = (u * often + start).sin() * 0.7 + (u * often * 2.7 + start * 1.9).sin() * 0.3;
                sink.AddLine(at(u, down + rough * wave));
            }
            sink.AddLine(at(1.0, 1.0));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            rt.FillGeometry(&shape, &rt.CreateSolidColorBrush(&ink(hex), None)?, None);
        }
    }
    Ok(())
}
