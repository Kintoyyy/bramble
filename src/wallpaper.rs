//! A small, blurred copy of the desktop wallpaper, for the Glass theme.
//!
//! A docked keyboard only ever has the wallpaper behind it, so drawing that blurred looks the
//! same as real frosted glass, and works with "Transparency effects" turned off in Windows.

use std::path::Path;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Interface, Result};

/// Screen pixels per pixel of the copy. Scaling back up does most of the blurring.
pub const SHRINK: u32 = 16;

pub struct Blurred {
    pub width: u32,
    pub height: u32,
    /// Opaque BGRA.
    pub pixels: Vec<u8>,
}

/// Needs COM on this thread. `screen` is in pixels; the picture fills it like Windows'
/// "Fill" setting does.
pub fn blurred(path: &Path, screen: (u32, u32)) -> Result<Blurred> {
    let (w, h) = (screen.0.div_ceil(SHRINK).max(1), screen.1.div_ceil(SHRINK).max(1));
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let file = HSTRING::from(path);
        let decoder = wic.CreateDecoderFromFilename(&file, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh)?;
        let grow = (w as f32 / fw as f32).max(h as f32 / fh as f32);
        let (sw, sh) = (((fw as f32 * grow).round() as u32).max(w), ((fh as f32 * grow).round() as u32).max(h));
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant)?;
        let format = wic.CreateFormatConverter()?;
        format.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let middle = WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        format.cast::<IWICBitmapSource>()?.CopyPixels(&middle, w * 4, &mut pixels)?;
        for _ in 0..3 {
            blur(&mut pixels, w as usize, h as usize, 2);
        }
        Ok(Blurred { width: w, height: h, pixels })
    }
}

/// One box blur in both directions; three of them are close to a Gaussian.
fn blur(px: &mut [u8], w: usize, h: usize, radius: usize) {
    let source = px.to_vec();
    let mut across = vec![0u8; px.len()];
    pass(&source, &mut across, w, h, radius, |along, line| (line * w + along) * 4);
    pass(&across, px, h, w, radius, |along, line| (along * w + line) * 4);
    px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
}

fn pass(from: &[u8], to: &mut [u8], len: usize, lines: usize, radius: usize, at: impl Fn(usize, usize) -> usize) {
    for line in 0..lines {
        for i in 0..len {
            for channel in 0..3 {
                let (lo, hi) = (i.saturating_sub(radius), (i + radius).min(len - 1));
                let sum: usize = (lo..=hi).map(|j| from[at(j, line) + channel] as usize).sum();
                to[at(i, line) + channel] = (sum / (hi - lo + 1)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blurring_spreads_a_dot_and_keeps_flat_areas() {
        let mut px = vec![100u8; 9 * 9 * 4];
        let middle = (4 * 9 + 4) * 4;
        px[middle] = 250;
        blur(&mut px, 9, 9, 1);
        assert!(px[middle] < 130 && px[middle + 4] > 100);
        assert_eq!(px[0], 100);
        assert_eq!(px[3], 255);
    }
}
