//! Renders the keyboard to PNG files without opening a window.
//! Usage: cargo run --example snapshot -- <output folder>

use bramble::apps::Group;
use bramble::clips::{Body, ClipPage, Clips, Picture, Pixels};
use bramble::commands::{CommandPage, Draft, Field, Saved};
use bramble::editor::{Editor, Part};
use bramble::bar::{Bar, BarPage, BarTarget};
use bramble::gestures::{Gesture, GesturePage};
use bramble::hold::{Popup, others};
use bramble::layout::{Playing, TOOLS, WheelPart, Layout, Mode, Rect, window_size};
use bramble::mods::Mods;
use bramble::motion::{Fx, Motion};
use bramble::panel::Panel;
use bramble::render::{ClipView, Live, Look, Painter, Strip};
use bramble::settings::{Item, Settings, Tab};
use bramble::theme::{ACCENTS, OwnTheme, Style, Theme, ThemeId};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Interface, Result};
use windows_numerics::Vector2;

#[path = "shared/hills.rs"]
mod hills;

const SCALE: f32 = 1.25;

/// A soft stand-in for blurred wallpaper, so frosted themes have something behind them.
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
    Other(&'a dyn Fn(&ID2D1RenderTarget) -> Result<()>),
    /// Something between the halves of the keyboard.
    Beside(&'a Layout, Live<'a>, &'a dyn Fn(&ID2D1RenderTarget) -> Result<()>),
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
            Page::Keys(..) | Page::Beside(..) => {
                let (l, look, live, draw) = match page {
                    Page::Keys(l, look, live) => (l, look, live, None),
                    Page::Beside(l, live, draw) => (l, Look::default(), live, Some(draw)),
                    Page::Other(_) => unreachable!(),
                };
                let base = layer()?;
                base.BeginDraw();
                painter.paint_base(&base, l, look)?;
                base.EndDraw(None, None)?;
                window.BeginDraw();
                painter.paint_frame(&window, l, look, &base.GetBitmap()?, None, &live)?;
                if let Some(draw) = draw {
                    draw(&window)?;
                }
            }
            Page::Other(draw) => {
                window.BeginDraw();
                painter.paint_background(&window, Rect::new(0.0, 0.0, w as f32, h as f32), None)?;
                draw(&window)?;
            }
        }
        window.EndDraw(None, None)?;
        let picture = layer()?;
        picture.BeginDraw();
        // "bare" as the third argument leaves out what is behind, to put it over something else.
        if painter.theme.style.glassy() && std::env::args().nth(3).is_none_or(|a| a != "bare") {
            let all = Rect::new(0.0, 0.0, w as f32, h as f32);
            match painter.theme.style {
                Style::Clear => hills::hills(&picture, painter.factory(), all)?,
                _ => backdrop(&picture, all.w, all.h)?,
            }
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

/// A made-up picture for the clipboard: hills under an evening sky.
fn picture() -> Body {
    let (width, height) = (320u32, 200u32);
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
            let hill = 0.62 + 0.10 * (u * 7.0).sin() + 0.05 * (u * 17.0 + 1.0).sin();
            let sun = ((u - 0.7).powi(2) * 2.56 + (v - 0.4).powi(2)).sqrt() < 0.09;
            let (r, g, b) = match () {
                _ if v > hill => (30.0 + 40.0 * (1.0 - v), 60.0 + 70.0 * (1.0 - v), 70.0),
                _ if sun => (255.0, 226.0, 150.0),
                _ => (70.0 + 180.0 * v * 1.4, 70.0 + 80.0 * v, 150.0 - 40.0 * v),
            };
            data.extend([b.min(255.0) as u8, g.min(255.0) as u8, r.min(255.0) as u8, 255]);
        }
    }
    let small = Pixels { width, height, data }.into();
    Body::Picture(Picture { png: vec![1].into(), width: 2560, height: 1600, small })
}

fn main() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    // "2/4" draws the second quarter, so that four of these can share the work.
    let part = std::env::args().nth(2).and_then(|p| p.split_once('/').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())));
    let (part, parts): (usize, usize) = part.unwrap_or((1, 1));
    let (portrait, landscape) = ((1600, 2560), (2560, 1600));
    let mut painter = Painter::new(Theme::new(ThemeId::Modern, ACCENTS[0]))?;
    let mut own = vec![OwnTheme { name: "My Midnight".into(), recipe: Theme::new(ThemeId::Modern, ACCENTS[3]).recipe() }];
    own[0].recipe.background = (0x0B1026, 1.0);
    own[0].recipe.key = (0x27305C, 1.0);
    own[0].recipe.special = (0x1A2145, 1.0);
    own[0].recipe.accent = 0xF2B84B;

    let still = Fx::new(Motion::Off);
    let idle = Mods::default();
    fn calm<'a>(fx: &'a Fx, mods: &'a Mods) -> Live<'a> {
        Live { fx, mods, caps: false, select: false, clips: false, commands: false, contacts: &[], pad_left: false, pad_right: false, strip: None, popup: None, wheel: None, caption: None }
    }
    let mut clips = Clips::default();
    let log = "Dec 30 09:14:02 web-1 nginx[812]: 10.0.0.7 - GET /health 200 0.002s\n".repeat(3000);
    for text in [&log, "The meeting moved to 15:00, same room.", "ssh deploy@web-1.example.com -p 2222", "https://github.com/Kintoyyy/bramble"] {
        clips.add(Body::Text(text.into()), 50);
    }
    clips.add(picture(), 50);
    clips.add(Body::Text("docker compose pull\ndocker compose up -d --remove-orphans\ndocker compose logs -f --tail=100 web\n".into()), 50);
    clips.list[3].file = Some("pinned.txt".into());

    for (i, theme) in ThemeId::ALL.into_iter().enumerate().skip(part - 1).step_by(parts) {
        let base = Settings::default().with(Item::Theme, i as i32);
        painter.use_settings(&base, &own);
        let name = theme.name().to_lowercase();
        let keys = |file: &str, s: Settings, screen: (i32, i32), nav: bool| {
            let size = window_size(&s, screen.0, screen.1, SCALE);
            let l = Layout::new(&s, nav, size.0 as f32, size.1 as f32, 1600.0, SCALE);
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Keys(&l, Look::default(), calm(&still, &idle)))
        };
        let split = Settings { mode: Mode::Split, ..base.clone() };
        keys("full", base.clone(), portrait, false)?;
        // Half the size, for overviews.
        let l = Layout::new(&base, false, 800.0, 255.0, 800.0, SCALE / 2.0);
        save(&painter, &format!("{out}\\theme-{name}.png"), (800, 255), Page::Keys(&l, Look::default(), calm(&still, &idle)))?;
        keys("full-landscape", base.clone(), landscape, false)?;
        keys("navigate", base.clone(), portrait, true)?;
        keys("split", split.clone(), portrait, false)?;
        keys("split-landscape", split.clone(), landscape, false)?;
        keys("split-no-trackpad", split.with(Item::Trackpad, 0), landscape, false)?;
        keys("mini", Settings { mode: Mode::Mini, ..base.clone() }, portrait, false)?;
        keys("trackpad-below", base.clone().with(Item::Place, 2).with(Item::FunctionRow, 1), portrait, false)?;

        // In use: typing with suggestions, a key going down, a finger on the pad.
        let size = window_size(&base, portrait.0, portrait.1, SCALE);
        let (w, h) = (size.0 as f32, size.1 as f32);
        let l = Layout::new(&base, false, w, h, 1600.0, SCALE);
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

        // Something plays, and a thumb is on the scroll strip.
        let song = calm(&still, &idle);
        for (file, mode, screen) in
            [("media", Mode::Full, portrait), ("media-landscape", Mode::Full, landscape), ("media-split", Mode::Split, portrait), ("media-mini", Mode::Mini, portrait)]
        {
            let s = Settings { mode, media: Playing::Yes, ..base.clone() };
            let size = window_size(&s, screen.0, screen.1, SCALE);
            let l = Layout::new(&s, false, size.0 as f32, size.1 as f32, 1600.0, SCALE);
            let track = l.pad.unwrap().wheel.unwrap().face;
            let part = if mode == Mode::Split { WheelPart::Down } else { WheelPart::Track };
            let live = Live { caption: Some("Night Drive \u{2013} The Lanterns"), wheel: Some((part, track.y + track.h * 0.6)), ..song };
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Keys(&l, Look::default(), live))?;
        }

        // Keys that are held show their other characters.
        for (file, mode, label, at) in [("hold", Mode::Full, "e", 1), ("hold-digit", Mode::Full, "4", 0), ("hold-mini", Mode::Mini, "o", 0)] {
            let s = Settings { mode, ..base.clone() };
            let size = window_size(&s, portrait.0, portrait.1, SCALE);
            let l = Layout::new(&s, false, size.0 as f32, size.1 as f32, 1600.0, SCALE);
            let k = l.keys.iter().find(|k| k.key.label == label).unwrap();
            let mut popup = Popup::new(&others(&k.key, false, false), k.face, l.width, SCALE);
            popup.chosen = Some(at);
            let live = Live { popup: Some(&popup), ..calm(&still, &idle) };
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Keys(&l, Look::default(), live))?;
        }

        let page = |file: &str, draw: &dyn Fn(&ID2D1RenderTarget) -> Result<()>| {
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Other(draw))
        };
        for tab in Tab::ALL {
            let mut p = Panel::new(tab, own.len(), w, h, SCALE);
            p.show_theme(i);
            let file = format!("settings-{}", tab.title().to_lowercase());
            page(&file, &|rt| painter.paint_panel(rt, &p, &base, &own, None, None))?;
        }
        // As small as the floating keyboard gets with a page open.
        for tab in [Tab::About, Tab::Trackpad, Tab::Themes] {
            let p = Panel::new(tab, own.len(), 850.0, 650.0, SCALE);
            let draw = |rt: &ID2D1RenderTarget| painter.paint_panel(rt, &p, &base, &own, None, None);
            save(&painter, &format!("{out}\\{name}-small-{}.png", tab.title().to_lowercase()), (850, 650), Page::Other(&draw))?;
        }
        let mut bar = Bar::default();
        page("bar", &|rt| painter.paint_bar_page(rt, &BarPage::new(Group::Other, &bar, w, h, SCALE), None, None))?;
        page("bar-terminal", &|rt| painter.paint_bar_page(rt, &BarPage::new(Group::Terminal, &Group::Terminal.bar(), w, h, SCALE), None, None))?;
        for (file, group, mode) in [
            ("terminal", Group::Terminal, Mode::Full),
            ("terminal-split", Group::Terminal, Mode::Split),
            ("terminal-mini", Group::Terminal, Mode::Mini),
            ("browser", Group::Browser, Mode::Full),
        ] {
            keys(file, Settings { mode, ..base.clone() }.suited(group), portrait, false)?;
        }
        let save_tool = TOOLS.iter().position(|t| t.0 == "save").unwrap() as u8;
        bar.put(save_tool, false, 3);
        let mut moving = BarPage::new(Group::Other, &bar, w, h, SCALE);
        let (_, r) = moving.left[3];
        moving.lifted = Some((save_tool, r.center().0 + 12.0, r.center().1 + 10.0));
        page("bar-drag", &|rt| painter.paint_bar_page(rt, &moving, None, None))?;
        let small = BarPage::new(Group::Other, &bar, 850.0, 650.0, SCALE);
        let draw = |rt: &ID2D1RenderTarget| painter.paint_bar_page(rt, &small, Some(BarTarget::Tool(0)), Some("The bar is full. Remove a button first."));
        save(&painter, &format!("{out}\\{name}-small-bar.png"), (850, 650), Page::Other(&draw))?;

        page("gestures", &|rt| painter.paint_gestures(rt, &GesturePage::new(None, w, h, SCALE), &base, None))?;
        page("gestures-choices", &|rt| painter.paint_gestures(rt, &GesturePage::new(Some(Gesture::Hold), w, h, SCALE), &base, None))?;
        for (file, picking) in [("small-gestures", None), ("small-gestures-choices", Some(Gesture::ThreeUp))] {
            let p = GesturePage::new(picking, 850.0, 650.0, SCALE);
            let draw = |rt: &ID2D1RenderTarget| painter.paint_gestures(rt, &p, &base, None);
            save(&painter, &format!("{out}\\{name}-{file}.png"), (850, 650), Page::Other(&draw))?;
        }

        let show = |p: &ClipPage, rt: &ID2D1RenderTarget| {
            painter.paint_clips(rt, &ClipView { page: p, clips: &clips, pressed: None, large: None, typing: false, on: true })
        };
        // In the place of the trackpad.
        for (file, mode, screen, place, open) in [
            ("clipboard", Mode::Full, portrait, 0, 0),
            ("clipboard-text", Mode::Full, portrait, 0, 1),
            ("clipboard-picture", Mode::Full, landscape, 0, 2),
            ("clipboard-landscape", Mode::Full, landscape, 0, 0),
            ("clipboard-below", Mode::Full, portrait, 2, 0),
            ("clipboard-mini", Mode::Mini, portrait, 0, 0),
            ("split-clipboard", Mode::Split, portrait, 0, 0),
            ("split-clipboard-open", Mode::Split, portrait, 0, 3),
            ("split-clipboard-landscape", Mode::Split, landscape, 0, 0),
        ] {
            let s = Settings { mode, clips: true, ..base.clone() }.with(Item::Place, place);
            let size = window_size(&s, screen.0, screen.1, SCALE);
            let l = Layout::new(&s, false, size.0 as f32, size.1 as f32, 1600.0, SCALE);
            let mut p = ClipPage::new(&clips, l.side.unwrap(), SCALE);
            p.open = match open {
                1 => clips.list.iter().find(|c| c.note.contains("3,000")).map(|c| c.id),
                2 => clips.list.iter().find(|c| c.body.is_picture()).map(|c| c.id),
                3 => clips.list.first().map(|c| c.id),
                _ => None,
            };
            p.fit(&clips, l.side.unwrap(), SCALE);
            p.scroll.at = if open == 1 { p.scroll.max * 0.3 } else { 0.0 };
            let live = Live { clips: true, ..calm(&still, &idle) };
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Beside(&l, live, &|rt| show(&p, rt)))?;
        }
        let list = [
            ("Logs", "docker compose logs -f --tail 100\n"),
            ("Web server", "ssh admin@web-1.example.com\n"),
            ("Update", "sudo apt update && sudo apt upgrade\n"),
            ("Disk space", "df -h\n"),
            ("Deploy", "cd /srv/shop\ngit pull\ndocker compose up -d\n"),
            ("Restart", "sudo systemctl restart "),
            ("Ports", "ss -tulpn\n"),
        ]
        .map(|(name, text)| Saved { name: name.into(), text: text.into() });
        for (file, mode, screen, place, draft) in [
            ("commands", Mode::Full, portrait, 0, 0),
            ("commands-new", Mode::Full, portrait, 0, 1),
            ("commands-empty", Mode::Full, portrait, 0, 2),
            ("commands-landscape", Mode::Full, landscape, 0, 1),
            ("commands-below", Mode::Full, portrait, 2, 0),
            ("commands-mini", Mode::Mini, portrait, 0, 0),
            ("commands-mini-new", Mode::Mini, portrait, 0, 1),
            ("commands-split", Mode::Split, portrait, 0, 0),
            ("commands-split-new", Mode::Split, portrait, 0, 1),
        ] {
            let s = Settings { mode, clips: true, ..base.clone() }.with(Item::Place, place);
            let size = window_size(&s, screen.0, screen.1, SCALE);
            let l = Layout::new(&s, false, size.0 as f32, size.1 as f32, 1600.0, SCALE);
            let list = if draft == 2 { &[][..] } else { &list[..] };
            let mut p = CommandPage::new(list, l.side.unwrap(), SCALE);
            if draft == 1 {
                let mut d = Draft::of(0, &list[0]);
                d.go_to(Field::Text);
                p.draft = Some(d);
                p.fit(list, l.side.unwrap(), SCALE);
            }
            let live = Live { commands: true, ..calm(&still, &idle) };
            save(&painter, &format!("{out}\\{name}-{file}.png"), size, Page::Beside(&l, live, &|rt| painter.paint_commands(rt, &p, list, None, None)))?;
        }
        let mut e = Editor::new(own[0].name.clone(), painter.theme.recipe(), true, w, h, SCALE);
        e.choose(Part::Key);
        page("editor", &|rt| painter.paint_editor(rt, &e, None))?;
    }
    Ok(())
}
