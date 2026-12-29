//! The pages that take the place of the keys: settings, clipboard and theme editor.

use super::material::Button as Kind;
use super::*;
use crate::bar::{Bar, BarPage, BarTarget};
use crate::clips::{Body, Card, Clip, ClipPage, ClipTarget, Clips, ROW_H, TEXT_SIZE};
use crate::commands::{CommandPage, CommandTarget, Draft, FIELD_TEXT, Field, Saved};
use crate::editor::{EditTarget, Editor, Knob, Part};
use crate::gestures::{Does, Gesture, GesturePage, PadTarget};
use crate::panel::{Button, Note, Panel, PanelTarget, Slider};
use crate::layout::TOOLS;
use crate::settings::Spec;
use crate::theme::{ACCENTS, ThemeId, over};

/// The clipboard page and what it shows.
pub struct ClipView<'a> {
    pub page: &'a ClipPage,
    pub clips: &'a Clips,
    pub pressed: Option<ClipTarget>,
    /// The open picture, sharp enough for its size on screen.
    pub large: Option<&'a Pixels>,
    /// A clip is being typed out right now.
    pub typing: bool,
    /// Whether anything is being remembered.
    pub on: bool,
}

/// Number of the large copy of a picture; its small one has the number of the clip.
pub const LARGE: u64 = 1 << 63;

impl Painter {
    /// Shows how much more there is.
    fn scrollbar(&self, rt: &ID2D1RenderTarget, body: Rect, at: f32, max: f32, s: f32) -> Result<()> {
        if max <= 0.0 {
            return Ok(());
        }
        let h = (body.h * body.h / (body.h + max)).max(30.0 * s);
        let bar = Rect::new(body.right() + 3.0 * s, body.y + (body.h - h) * at / max, 4.0 * s, h);
        unsafe { rt.FillRoundedRectangle(&rounded(bar, 2.0 * s), &self.solid(rt, self.theme.legend, 0.7)?) };
        Ok(())
    }

    // ---- settings --------------------------------------------------------

    pub fn paint_panel(&self, rt: &ID2D1RenderTarget, p: &Panel, settings: &Settings, own: &[OwnTheme], pressed: Option<PanelTarget>, status: Option<&str>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        if let Some((_, r)) = p.tabs.first() {
            self.divider(rt, p.body.x, r.bottom() - 1.0, p.body.w)?;
        }
        for (tab, r) in &p.tabs {
            self.tab(rt, *r, tab.title(), *tab == p.tab, pressed == Some(PanelTarget::Tab(*tab)), s)?;
        }
        self.icon_button(rt, p.close, "\u{E8BB}", 14.0 * s, (t.letter, 1.0), pressed == Some(PanelTarget::Close), s)?;

        let down = p.scroll.at.round();
        let shown = |r: Rect| Some(Rect { y: r.y - down, ..r }).filter(|r| r.bottom() > p.body.y && r.y < p.body.bottom());
        unsafe { rt.PushAxisAlignedClip(&rectf(p.body), D2D1_ANTIALIAS_MODE_ALIASED) };
        for (i, r) in p.themes.iter().enumerate() {
            if let Some(r) = shown(*r) {
                self.theme_card(rt, r, i, settings, own, pressed, s)?;
            }
        }
        for n in &p.notes {
            if let Some(r) = shown(n.card) {
                self.note(rt, p, n, r)?;
            }
        }
        for row in &p.rows {
            if shown(row.card).is_none() {
                continue;
            }
            let up = |r: Rect| Rect { y: r.y - down, ..r };
            let (first, last) = p.ends(row.card);
            self.list_item(rt, up(row.card), first, last, t.special, s)?;
            let spec = row.item.spec();
            let size = (15.0 * s).min(row.title.w / (spec.title.chars().count() as f32 * 0.52));
            self.write(rt, spec.title, Font::Label, up(row.title), size, (t.letter, 1.0))?;
            let chosen = settings.value(row.item);
            if let Some(r) = row.switch {
                self.switch(rt, up(r), chosen == 1, s)?;
            }
            if let Some(x) = row.slider {
                let x = Slider { value: up(x.value), less: up(x.less), track: up(x.track), more: up(x.more) };
                self.setting_slider(rt, &x, spec, chosen, pressed, s)?;
            }
            let cells: Vec<Rect> = row.choices.iter().map(|r| up(*r)).collect();
            if row.item == Item::Accent {
                for (r, hex) in cells.iter().zip(ACCENTS) {
                    self.swatch(rt, *r, hex, hex == t.accent, s)?;
                }
                continue;
            }
            let touched = (0..cells.len()).find(|i| pressed == Some(PanelTarget::Choose(row.item, *i)));
            self.segments(rt, &cells, spec.options(), chosen as usize, touched, s)?;
        }
        for (b, r) in &p.buttons {
            let Some(at) = shown(*r) else { continue };
            let touched = pressed == Some(PanelTarget::Button(*b));
            let icon = match b {
                Button::NewTheme => "\u{E710}",
                Button::ThemeFolder => "\u{E838}",
                _ => {
                    let (first, last) = p.ends(*r);
                    self.list_item(rt, at, first, last, t.special, s)?;
                    let done = status.filter(|_| *b == Button::Forget);
                    let w = (260.0 * s).min(at.w * 0.8);
                    let middle = Rect { x: at.center().0 - w / 2.0, w, ..at }.inset(3.0 * s);
                    self.button(rt, middle, done.unwrap_or(b.title()), Kind::Outlined, touched, s)?;
                    continue;
                }
            };
            self.fill(rt, at, 12.0 * s, t.special)?;
            if touched {
                self.fill(rt, at, 12.0 * s, (t.letter, 0.10))?;
            }
            // Like a floating action button.
            let d = 48.0 * s;
            let (x, y) = (at.center().0, at.y + (at.h - 34.0 * s) / 2.0);
            let spot = Rect::new(x - d / 2.0, y - d / 2.0, d, d);
            self.fill(rt, spot, 16.0 * s, t.tonal())?;
            self.write(rt, icon, Font::Icon, spot, 20.0 * s, (t.letter, 1.0))?;
            let below = Rect { y: at.bottom() - 44.0 * s, h: 36.0 * s, ..at };
            self.fitted(rt, b.title(), Font::Word, below.inset(4.0 * s), 14.0 * s, (t.letter, 1.0))?;
        }
        unsafe { rt.PopAxisAlignedClip() };
        self.scrollbar(rt, p.body, p.scroll.at, p.scroll.max, s)
    }

    fn note(&self, rt: &ID2D1RenderTarget, p: &Panel, n: &Note, r: Rect) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        let (first, last) = p.ends(n.card);
        self.list_item(rt, r, first, last, t.special, s)?;
        let (x, y) = (n.first_line(s).0, r.y + n.first_line(s).1 - n.card.y);
        let w = r.right() - x - 6.0 * s;
        let title = Rect::new(x, r.y + 12.0 * s, w, 30.0 * s);
        self.write(rt, n.title, Font::Label, title, if n.legal { 16.0 } else { 20.0 } * s, (t.letter, 1.0))?;
        let (size, line) = n.sizes();
        let (font, ink) = if n.legal { (Font::Code, t.legend) } else { (Font::Label, t.letter) };
        for (i, text) in n.text.lines().enumerate() {
            let at = Rect::new(x, y + i as f32 * line * s, w, line * s);
            if at.bottom() > p.body.y && at.y < p.body.bottom() {
                self.write(rt, text, font, at, size * s, (ink, 1.0))?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn theme_card(&self, rt: &ID2D1RenderTarget, r: Rect, i: usize, settings: &Settings, own: &[OwnTheme], pressed: Option<PanelTarget>, s: f32) -> Result<()> {
        let t = &self.theme;
        let built_in = ThemeId::ALL.get(i).copied();
        let mine = i.checked_sub(ThemeId::ALL.len()).and_then(|i| own.get(i));
        let (name, theme, current) = match (built_in, mine) {
            (Some(id), _) => {
                (id.name(), settings.built_in(id), settings.own_theme.is_none() && settings.theme_id() == id)
            }
            (_, Some(o)) => (&o.name[..], Theme::of(&o.recipe), settings.own_theme.as_ref() == Some(&o.name)),
            _ => return Ok(()),
        };
        self.fill(rt, r, 12.0 * s, if current { t.tonal() } else { t.special })?;
        if pressed == Some(PanelTarget::UseTheme(i)) {
            self.fill(rt, r, 12.0 * s, (t.letter, 0.10))?;
        }
        self.sample(rt, Panel::sample(r, s), theme, s, false)?;
        let edit = Panel::edit(r, s);
        let title = Rect { x: r.x + 14.0 * s, w: edit.x - r.x - 16.0 * s, ..edit };
        self.fitted(rt, name, Font::Label, title, 15.0 * s, (t.letter, 1.0))?;
        self.icon_button(rt, edit, "\u{E70F}", 16.0 * s, (t.letter, 0.9), pressed == Some(PanelTarget::EditTheme(i)), s)?;
        if current {
            self.stroke(rt, r, 12.0 * s, (t.accent, 1.0), 3.0 * s)?;
        }
        Ok(())
    }

    /// A few keys in some theme. Frosted ones have something colourful behind them; if nothing
    /// is blurred, there are the squares that stand for "see-through" everywhere.
    fn sample(&self, rt: &ID2D1RenderTarget, r: Rect, theme: Theme, s: f32, large: bool) -> Result<()> {
        let radius = 8.0 * s;
        let other = self.dressed(theme);
        unsafe {
            if theme.style == Style::Clear {
                self.squares(rt, r, 8.0 * s)?;
            } else if theme.style == Style::Frosted {
                let stops = [(0.0, 0x1C4E9E, 1.0), (0.5, 0x6A4BB8, 1.0), (1.0, 0xC65B7C, 1.0)];
                rt.FillRoundedRectangle(&rounded(r, radius), &self.linear(rt, v(r.x, r.y), v(r.right(), r.bottom()), &stops)?);
            }
            let (hex, a) = theme.background;
            rt.FillRoundedRectangle(&rounded(r, radius), &self.solid(rt, hex, a)?);
        }
        let l = Layout::sample(r.inset(3.0 * s), s, large);
        for (i, k) in l.keys.iter().enumerate() {
            // One key is held down, so that this look can be judged as well.
            let press = if large && i == 2 { 1.0 } else { 0.0 };
            let light = if large && k.key.action == Action::Mod(Mod::Shift) { Light::Next } else { Light::None };
            other.key_at(rt, &l, k, k.face, Look::default(), light, press)?;
        }
        Ok(())
    }

    fn squares(&self, rt: &ID2D1RenderTarget, r: Rect, size: f32) -> Result<()> {
        let size = size.round();
        unsafe {
            rt.PushAxisAlignedClip(&rectf(r), D2D1_ANTIALIAS_MODE_ALIASED);
            let drawn = (|| {
                rt.FillRectangle(&rectf(r), &self.solid(rt, 0x53565C, 1.0)?);
                let light = self.solid(rt, 0x6C7077, 1.0)?;
                let (columns, rows) = ((r.w / size).ceil() as usize, (r.h / size).ceil() as usize);
                for (x, y) in (0..rows).flat_map(|y| (0..columns).map(move |x| (x, y))).filter(|(x, y)| (x + y) % 2 == 0) {
                    let at = Rect::new(r.x.round() + size * x as f32, r.y.round() + size * y as f32, size, size);
                    rt.FillRectangle(&rectf(at), &light);
                }
                Ok(())
            })();
            rt.PopAxisAlignedClip();
            drawn
        }
    }

    fn setting_slider(&self, rt: &ID2D1RenderTarget, x: &Slider, spec: &Spec, value: i32, pressed: Option<PanelTarget>, s: f32) -> Result<()> {
        let t = &self.theme;
        self.fitted(rt, &spec.show(value), Font::Word, x.value, 15.0 * s, (t.accent_text, 1.0))?;
        for (up, r, icon) in [(false, x.less, "\u{E738}"), (true, x.more, "\u{E710}")] {
            let touched = pressed == Some(PanelTarget::Nudge(spec.item, up));
            self.icon_button(rt, r, icon, 13.0 * s, (t.letter, 0.9), touched, s)?;
        }
        let held = pressed == Some(PanelTarget::Slide(spec.item));
        self.slider(rt, Panel::rail(x.track, s), spec.part(value), &[], held, s)
    }

    fn swatch(&self, rt: &ID2D1RenderTarget, r: Rect, hex: u32, chosen: bool, s: f32) -> Result<()> {
        let (x, y) = r.center();
        let radius = (r.h.min(r.w) / 2.0 - 5.0 * s).min(14.0 * s);
        let circle = |radius: f32| D2D1_ELLIPSE { point: v(x, y), radiusX: radius, radiusY: radius };
        unsafe {
            rt.FillEllipse(&circle(radius), &self.solid(rt, hex, 1.0)?);
            rt.DrawEllipse(&circle(radius), &self.solid(rt, self.theme.legend, 0.5)?, 1.0, None);
            if chosen {
                rt.DrawEllipse(&circle(radius + 3.0 * s), &self.solid(rt, self.theme.letter, 1.0)?, 2.0 * s, None);
            }
        }
        Ok(())
    }

    // ---- clipboard -------------------------------------------------------

    pub fn paint_clips(&self, rt: &ID2D1RenderTarget, view: &ClipView) -> Result<()> {
        let (t, p) = (&self.theme, view.page);
        let s = p.scale;
        let open = p.open.and_then(|id| view.clips.find(id));
        for (target, r) in &p.header {
            let title = match target {
                ClipTarget::Pin(_) if !open.is_some_and(Clip::pinned) => "Pin",
                ClipTarget::TypeOut(_) if view.typing => "Stop",
                _ => ClipPage::title(*target, p.sure),
            };
            let touched = view.pressed == Some(*target);
            if p.compact {
                self.compact_button(rt, *r, *target, view, open.is_some_and(Clip::pinned), s)?;
                continue;
            }
            let kind = match target {
                ClipTarget::Filter(f) => {
                    self.chip(rt, *r, title, *f == p.filter, touched, s)?;
                    continue;
                }
                ClipTarget::Close | ClipTarget::Back => {
                    self.icon_button(rt, *r, title, 15.0 * s, (t.letter, 1.0), touched, s)?;
                    continue;
                }
                ClipTarget::Paste(_) => Kind::Filled,
                ClipTarget::TypeOut(_) if view.typing => Kind::Filled,
                ClipTarget::Delete(_) => Kind::Danger,
                ClipTarget::Clear if p.sure => Kind::Danger,
                ClipTarget::Clear => Kind::Text,
                _ => Kind::Tonal,
            };
            self.button(rt, *r, title, kind, touched, s)?;
        }
        unsafe { rt.PushAxisAlignedClip(&rectf(p.body), D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = match open {
            Some(clip) => self.open_clip(rt, clip, view),
            None => self.clip_cards(rt, view),
        };
        unsafe { rt.PopAxisAlignedClip() };
        drawn?;
        if open.is_none() && p.cards.is_empty() {
            let text = match () {
                _ if p.compact => "Nothing here yet",
                _ if !view.on => "The clipboard is switched off in the settings",
                _ if view.clips.list.is_empty() => "What you copy shows up here: text and pictures",
                _ => "Nothing here",
            };
            self.write(rt, text, Font::Word, p.body, 16.0 * s, (t.legend, 1.0))?;
        }
        self.scrollbar(rt, p.body, p.scroll.at, p.scroll.max, s)
    }

    /// A round button with an icon; the one that matters most is filled.
    fn compact_button(&self, rt: &ID2D1RenderTarget, r: Rect, target: ClipTarget, view: &ClipView, pinned: bool, s: f32) -> Result<()> {
        let t = &self.theme;
        let (icon, fill, ink) = match target {
            ClipTarget::TypeOut(_) if view.typing => ("\u{E71A}", Some(t.accent_ink()), t.on_accent),
            ClipTarget::Paste(_) => (ClipPage::icon(target), Some(t.accent_ink()), t.on_accent),
            ClipTarget::Filter(f) if f == view.page.filter => (ClipPage::icon(target), Some(t.tonal()), t.letter),
            ClipTarget::Clear if view.page.sure => ("\u{E73E}", Some((t.locked, 0.25)), t.locked),
            ClipTarget::Delete(_) => (ClipPage::icon(target), None, t.locked),
            ClipTarget::Pin(_) if pinned => ("\u{E841}", None, t.accent_text),
            _ => (ClipPage::icon(target), None, t.letter),
        };
        if let Some(fill) = fill {
            let d = (40.0 * s).min(r.w).min(r.h);
            let (x, y) = r.center();
            self.fill(rt, Rect::new((x - d / 2.0).round(), (y - d / 2.0).round(), d, d), d / 2.0, fill)?;
        }
        self.icon_button(rt, r, icon, 15.5 * s, (ink, 1.0), view.pressed == Some(target), s)
    }

    fn clip_cards(&self, rt: &ID2D1RenderTarget, view: &ClipView) -> Result<()> {
        let (t, s) = (&self.theme, view.page.scale);
        for (id, at) in view.page.visible() {
            let Some(clip) = view.clips.find(id) else { continue };
            let touched = view.pressed == Some(ClipTarget::Paste(id));
            self.fill(rt, at, 12.0 * s, t.special)?;
            if touched {
                self.fill(rt, at, 12.0 * s, (t.letter, 0.10))?;
            }
            let inner = Card::content(at, s).inset(10.0 * s);
            let note = Rect::new(inner.x, inner.bottom() - 14.0 * s, inner.w, 18.0 * s);
            let content = Rect { h: note.y - inner.y - 4.0 * s, ..inner };
            match &clip.body {
                Body::Text(_) => {
                    // Logs and code keep their lines; a sentence or an address shows as a whole.
                    let font = if clip.preview.lines().count() > 2 { Font::Code } else { Font::Wrapped };
                    self.write(rt, &clip.preview, font, content, 12.5 * s, (t.letter, 0.95))?;
                }
                Body::Picture(p) => {
                    let picture = self.picture(rt, id, &p.small)?;
                    self.framed(rt, &picture, content, false)?;
                }
            }
            self.write(rt, &clip.note, Font::Label, note, 11.5 * s, (t.legend, 1.0))?;
            let buttons = [
                (ClipTarget::Pin(id), Card::pin(at, s), if clip.pinned() { "\u{E841}" } else { "\u{E718}" }),
                (ClipTarget::Open(id), Card::open(at, s), "\u{E740}"),
            ];
            for (target, r, icon) in buttons {
                let lit = target == ClipTarget::Pin(id) && clip.pinned();
                let ink = if lit { (t.accent_text, 1.0) } else { (t.letter, 0.8) };
                self.icon_button(rt, r, icon, 16.0 * s, ink, view.pressed == Some(target), s)?;
            }
        }
        Ok(())
    }

    /// Draws a picture as large as fits, on the left or in the middle.
    fn framed(&self, rt: &ID2D1RenderTarget, picture: &ID2D1Bitmap, room: Rect, middle: bool) -> Result<()> {
        unsafe {
            let size = picture.GetSize();
            let by = (room.w / size.width).min(room.h / size.height);
            let (w, h) = (size.width * by, size.height * by);
            let x = if middle { room.x + (room.w - w) / 2.0 } else { room.x };
            let to = Rect::new(x.round(), (room.y + (room.h - h) / 2.0).round(), w, h);
            rt.DrawBitmap(picture, Some(&rectf(to)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            self.stroke(rt, to, 0.0, (self.theme.legend, 0.35), 1.0)
        }
    }

    fn open_clip(&self, rt: &ID2D1RenderTarget, clip: &Clip, view: &ClipView) -> Result<()> {
        let (t, p) = (&self.theme, view.page);
        let s = p.scale;
        self.fill(rt, p.body, 12.0 * s, t.special)?;
        match &clip.body {
            Body::Picture(small) => {
                let picture = match view.large {
                    Some(large) => self.picture(rt, clip.id | LARGE, large)?,
                    None => self.picture(rt, clip.id, &small.small)?,
                };
                self.framed(rt, &picture, p.body.inset(8.0 * s), true)?;
            }
            Body::Text(text) => {
                let (rows, mut y) = p.visible_rows();
                let h = (ROW_H * s).round();
                for (from, to) in rows {
                    let line = Rect::new(p.body.x + 14.0 * s, y, p.body.w - 20.0 * s, h);
                    let line_text = text[*from..*to].trim_end_matches('\r').replace('\t', "    ");
                    self.write(rt, &line_text, Font::Code, line, TEXT_SIZE * s, (t.letter, 1.0))?;
                    y += h;
                }
            }
        }
        let note = Rect::new(p.body.right() - 200.0 * s, p.body.bottom() - 32.0 * s, 188.0 * s, 24.0 * s);
        self.fill(rt, note, 8.0 * s, (t.background.0, 0.8))?;
        self.fitted(rt, &clip.note, Font::Word, note.inset(4.0 * s), 12.0 * s, (t.legend, 1.0))
    }

    // ---- action bar ------------------------------------------------------

    pub fn paint_bar_page(&self, rt: &ID2D1RenderTarget, p: &BarPage, pressed: Option<BarTarget>, status: Option<&str>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        self.write(rt, "Action bar", Font::Label, p.title, 18.0 * s, (t.letter, 1.0))?;
        let hint = status.unwrap_or("Tap to add or remove. Drag to move.");
        self.fitted(rt, hint, Font::Word, p.hint.inset(6.0 * s), 14.0 * s, (if status.is_some() { t.accent_text } else { t.legend }, 1.0))?;
        self.button(rt, p.reset.inset(3.0 * s), "Reset", Kind::Text, pressed == Some(BarTarget::Reset), s)?;
        self.button(rt, p.done.inset(3.0 * s), "Done", Kind::Filled, pressed == Some(BarTarget::Done), s)?;
        self.divider(rt, p.body.x, p.body.y - 1.0, p.body.w)?;

        let down = p.scroll.at.round();
        let up = |r: Rect| Rect { y: r.y - down, ..r };
        unsafe { rt.PushAxisAlignedClip(&rectf(p.body), D2D1_ANTIALIAS_MODE_ALIASED) };
        for (g, r) in &p.groups {
            self.chip(rt, up(*r), g.title(), *g == p.group, pressed == Some(BarTarget::Group(*g)), s)?;
        }
        for (text, r) in &p.headings {
            self.write(rt, text, Font::Label, Rect { x: r.x + 6.0 * s, ..up(*r) }, 13.0 * s, (t.accent_text, 1.0))?;
        }
        for r in &p.cards {
            self.fill(rt, up(*r), 16.0 * s, t.special)?;
        }
        let held = p.lifted.map(|l| l.0);
        for (list, badge) in [(&p.left, "\u{E738}"), (&p.right, "\u{E738}"), (&p.others, "\u{E710}")] {
            for (tool, r) in list {
                let face = up(*r).inset(3.0 * s);
                if held == Some(*tool) {
                    self.stroke(rt, face, 12.0 * s, (t.accent, 0.8), 2.0 * s)?;
                    continue;
                }
                let fill = if badge == "\u{E710}" { t.special } else { t.key };
                self.fill(rt, face, 12.0 * s, fill)?;
                if pressed == Some(BarTarget::Tool(*tool)) {
                    self.fill(rt, face, 12.0 * s, (t.letter, 0.12))?;
                }
                self.tool(rt, *tool, face, (t.letter, 1.0), t.legend, s)?;
                if !Bar::fixed(*tool) {
                    let corner = Rect::new(face.right() - 15.0 * s, face.y + 2.0 * s, 13.0 * s, 13.0 * s);
                    self.write(rt, badge, Font::Icon, corner, 8.0 * s, (t.accent_text, 1.0))?;
                }
            }
        }
        unsafe { rt.PopAxisAlignedClip() };
        self.scrollbar(rt, p.body, p.scroll.at, p.scroll.max, s)?;
        if let Some((tool, x, y)) = p.lifted {
            // A little above the finger, so that it can be seen.
            let (w, h) = (70.0 * s, 66.0 * s);
            let r = Rect::new(x - w / 2.0, y - h * 0.72, w, h);
            let fill = (mix(t.background.0, t.accent, 0.62), 1.0);
            self.fill(rt, r, 14.0 * s, fill)?;
            self.tool(rt, tool, r, (t.on(fill), 1.0), t.on(fill), s)?;
        }
        Ok(())
    }

    // ---- command keys ----------------------------------------------------

    pub fn paint_commands(&self, rt: &ID2D1RenderTarget, p: &CommandPage, saved: &[Saved], pressed: Option<CommandTarget>, status: Option<&str>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        let title = match &p.draft {
            None => "Commands",
            Some(Draft { sure: true, .. }) => "Delete it?",
            Some(Draft { of: None, .. }) => "New",
            Some(_) => "Change",
        };
        let ink = if status.is_some() { t.accent_text } else { t.letter };
        let title = status.unwrap_or(title);
        let size = (17.0 * s).min(p.title.w / (title.chars().count() as f32 * 0.6));
        // Where there is no room to read it, the buttons have to do.
        if size > 8.0 * s {
            self.write(rt, title, Font::Label, p.title, size, (ink, 1.0))?;
        }
        let sure = p.draft.as_ref().is_some_and(|d| d.sure);
        for (target, r) in &p.header {
            let touched = pressed == Some(*target);
            let (name, icon, kind) = match target {
                CommandTarget::Close | CommandTarget::Cancel => ("", "\u{E8BB}", Kind::Text),
                CommandTarget::Earlier => ("", "\u{E70E}", Kind::Text),
                CommandTarget::Later => ("", "\u{E70D}", Kind::Text),
                CommandTarget::New => ("New", "\u{E710}", Kind::Filled),
                CommandTarget::Delete => (if sure { "Delete?" } else { "Delete" }, if sure { "\u{E73E}" } else { "\u{E74D}" }, Kind::Danger),
                _ => ("Save", "\u{E73E}", Kind::Filled),
            };
            if !p.compact && !name.is_empty() {
                self.button(rt, r.inset(3.0 * s), name, kind, touched, s)?;
                continue;
            }
            if kind == Kind::Filled || (kind == Kind::Danger && sure) {
                let d = (40.0 * s).min(r.w).min(r.h);
                let (x, y) = r.center();
                let fill = if kind == Kind::Filled { t.accent_ink() } else { (t.locked, 0.25) };
                self.fill(rt, Rect::new((x - d / 2.0).round(), (y - d / 2.0).round(), d, d), d / 2.0, fill)?;
            }
            let ink = match kind {
                Kind::Filled => t.on_accent,
                Kind::Danger => t.locked,
                _ => t.letter,
            };
            self.icon_button(rt, *r, icon, 15.0 * s, (ink, 1.0), touched, s)?;
        }
        if let Some(draft) = &p.draft {
            return self.command_draft(rt, p, draft, pressed);
        }
        if saved.is_empty() {
            let (x, y) = p.body.center();
            for (i, line) in ["Save a command here once,", "then type it with one tap."].iter().enumerate() {
                let at = Rect::new(x - p.body.w / 2.0, y + (i as f32 - 1.0) * 24.0 * s, p.body.w, 24.0 * s);
                self.fitted(rt, line, Font::Word, at, 15.0 * s, (t.legend, 1.0))?;
            }
            return Ok(());
        }
        unsafe { rt.PushAxisAlignedClip(&rectf(p.body), D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = self.command_cards(rt, p, saved, pressed);
        unsafe { rt.PopAxisAlignedClip() };
        drawn?;
        self.scrollbar(rt, p.body, p.scroll.at, p.scroll.max, s)
    }

    fn command_cards(&self, rt: &ID2D1RenderTarget, p: &CommandPage, saved: &[Saved], pressed: Option<CommandTarget>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        for (i, r) in p.visible() {
            let Some(c) = saved.get(i) else { continue };
            self.fill(rt, r, 12.0 * s, t.special)?;
            if pressed == Some(CommandTarget::Run(i)) {
                self.fill(rt, r, 12.0 * s, (t.letter, 0.12))?;
            }
            let edit = CommandPage::edit(r, s);
            let room = Rect { x: r.x + 14.0 * s, w: edit.x - r.x - 16.0 * s, ..r };
            let name = Rect { y: r.y + 8.0 * s, h: 26.0 * s, ..room };
            let size = (15.5 * s).min(room.w / (c.name.chars().count().max(1) as f32 * 0.54)).max(11.0 * s);
            self.write(rt, &c.name, Font::Label, name, size, (t.letter, 1.0))?;
            let size = (12.0 * s).round();
            let columns = (room.w / (size * 0.586)) as usize;
            let mut text = c.preview() + if c.enters() { " \u{23CE}" } else { "" };
            if text.chars().count() > columns {
                text = text.chars().take(columns.saturating_sub(1)).chain(['\u{2026}']).collect();
            }
            self.write(rt, &text, Font::Code, Rect { y: r.y + 37.0 * s, h: 20.0 * s, ..room }, size, (t.legend, 1.0))?;
            self.icon_button(rt, edit, "\u{E70F}", 15.0 * s, (t.letter, 0.8), pressed == Some(CommandTarget::Edit(i)), s)?;
        }
        Ok(())
    }

    /// Material's text fields, and a row with a switch.
    fn command_draft(&self, rt: &ID2D1RenderTarget, p: &CommandPage, draft: &Draft, pressed: Option<CommandTarget>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        for (field, label) in [(Field::Name, "Name"), (Field::Text, "Command")] {
            let r = p.fields[field as usize];
            let current = draft.field == field;
            self.fill(rt, r, 10.0 * s, t.special)?;
            if pressed == Some(CommandTarget::Field(field)) {
                self.fill(rt, r, 10.0 * s, (t.letter, 0.08))?;
            }
            self.stroke(rt, r, 10.0 * s, if current { (t.accent, 1.0) } else { t.outline() }, if current { 2.0 } else { 1.0 } * s)?;
            let line = CommandPage::line(r, s);
            let above = Rect { y: r.y + 4.0 * s, h: line.y - r.y - 2.0 * s, ..line };
            self.write(rt, label, Font::Label, above, (12.0 * s).min(above.h * 0.8), (if current { t.accent_text } else { t.legend }, 1.0))?;
            let (letter, room) = CommandPage::letters(r, s);
            let (_, shown, caret) = draft.window(field, room);
            let size = (FIELD_TEXT * s).round();
            let y = (line.center().1 - size * 0.62).round();
            self.write(rt, &shown, Font::Code, Rect { y, h: size * 1.4, w: line.w + 8.0 * s, ..line }, size, (t.letter, 1.0))?;
            if current {
                let x = (line.x + caret as f32 * letter).round();
                self.fill(rt, Rect::new(x, y - 1.0 * s, 2.0 * s, size * 1.35), 0.0, (t.accent_text, 1.0))?;
            }
        }
        let r = p.enter;
        self.fill(rt, r, 10.0 * s, t.special)?;
        if pressed == Some(CommandTarget::Enter) {
            self.fill(rt, r, 10.0 * s, (t.letter, 0.08))?;
        }
        let (w, h) = (52.0 * s, 32.0 * s);
        let switch = Rect::new(r.right() - w - 12.0 * s, (r.center().1 - h / 2.0).round(), w, h);
        let title = "Press Enter afterwards";
        let room = Rect { x: r.x + 14.0 * s, w: switch.x - r.x - 20.0 * s, ..r };
        let size = (15.0 * s).min(room.w / (title.len() as f32 * 0.52));
        self.write(rt, title, Font::Label, room, size, (t.letter, 1.0))?;
        self.switch(rt, switch, draft.enter, s)
    }

    // ---- trackpad shortcuts ----------------------------------------------

    pub fn paint_gestures(&self, rt: &ID2D1RenderTarget, p: &GesturePage, settings: &Settings, pressed: Option<PadTarget>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        let title = p.picking.map_or("Trackpad shortcuts", Gesture::title);
        self.write(rt, title, Font::Label, p.title, 18.0 * s, (t.letter, 1.0))?;
        let hint = if p.picking.is_some() { "What should it do?" } else { "Tap one to change what it does." };
        if p.hint.w > 180.0 * s {
            self.fitted(rt, hint, Font::Word, p.hint.inset(6.0 * s), 14.0 * s, (t.legend, 1.0))?;
        }
        if p.picking.is_some() {
            self.icon_button(rt, p.back, "\u{E72B}", 15.0 * s, (t.letter, 1.0), pressed == Some(PadTarget::Back), s)?;
        } else {
            self.button(rt, p.reset.inset(3.0 * s), "Reset", Kind::Text, pressed == Some(PadTarget::Reset), s)?;
            self.button(rt, p.done.inset(3.0 * s), "Done", Kind::Filled, pressed == Some(PadTarget::Done), s)?;
        }
        self.divider(rt, p.body.x, p.body.y - 1.0, p.body.w)?;
        unsafe { rt.PushAxisAlignedClip(&rectf(p.body), D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = match p.picking {
            Some(g) => self.gesture_choices(rt, p, settings.gestures.get(g), pressed),
            None => self.gesture_list(rt, p, settings, pressed),
        };
        unsafe { rt.PopAxisAlignedClip() };
        drawn?;
        self.scrollbar(rt, p.body, p.scroll.at, p.scroll.max, s)
    }

    fn gesture_list(&self, rt: &ID2D1RenderTarget, p: &GesturePage, settings: &Settings, pressed: Option<PadTarget>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        let down = p.scroll.at.round();
        let up = |r: Rect| Rect { y: r.y - down, ..r };
        let pad = 14.0 * s;
        for (g, card) in &p.rows {
            let (r, (first, last)) = (up(*card), p.ends(*card));
            self.list_item(rt, r, first, last, t.special, s)?;
            if pressed == Some(PadTarget::Gesture(*g)) {
                self.list_item(rt, r, first, last, (t.letter, 0.10), s)?;
            }
            let half = (r.w * 0.52).round();
            let title = Rect { x: r.x + pad, w: half - pad, ..r };
            let size = (15.0 * s).min(title.w / (g.title().chars().count() as f32 * 0.52));
            self.write(rt, g.title(), Font::Label, title, size, (t.letter, 1.0))?;
            let does = settings.gestures.get(*g);
            let ink = if does == Does::Nothing { (t.legend, 1.0) } else { (t.accent_text, 1.0) };
            let next = Rect::new(r.right() - 34.0 * s, r.y, 26.0 * s, r.h);
            self.write(rt, "\u{E76C}", Font::Icon, next, 11.0 * s, (t.legend, 1.0))?;
            let icon = Rect::new(r.x + half, r.y, 34.0 * s, r.h);
            self.does_icon(rt, does, icon, ink, s)?;
            let name = Rect { x: icon.right() + 6.0 * s, w: next.x - icon.right() - 8.0 * s, ..r };
            let size = (14.5 * s).min(name.w / (does.title().chars().count() as f32 * 0.52));
            self.write(rt, does.title(), Font::Label, name, size, ink)?;
        }

        let row = &p.swipe;
        let (first, last) = p.ends(row.card);
        self.list_item(rt, up(row.card), first, last, t.special, s)?;
        let spec = row.item.spec();
        let size = (15.0 * s).min(row.title.w / (spec.title.chars().count() as f32 * 0.52));
        self.write(rt, spec.title, Font::Label, up(row.title), size, (t.letter, 1.0))?;
        let cells: Vec<Rect> = row.choices.iter().map(|r| up(*r)).collect();
        let touched = (0..cells.len()).find(|i| pressed == Some(PadTarget::Swipe(*i)));
        self.segments(rt, &cells, spec.options(), settings.get(row.item), touched, s)?;

        let (r, (first, last)) = (up(p.note), p.ends(p.note));
        self.list_item(rt, r, first, last, t.special, s)?;
        let text = Rect { x: r.x + pad, w: p.windows.x - r.x - pad - 8.0 * s, ..r };
        for (i, line) in ["Windows takes three fingers for itself.", "Switch that off there to use them here."].iter().enumerate() {
            let at = Rect { y: r.center().1 + (i as f32 - 1.0) * 18.0 * s, h: 18.0 * s, ..text };
            let size = (13.0 * s).min(at.w / (line.chars().count() as f32 * 0.5));
            self.write(rt, line, Font::Label, at, size, (t.legend, 1.0))?;
        }
        self.button(rt, up(p.windows).inset(4.0 * s), "Windows settings", Kind::Outlined, pressed == Some(PadTarget::Windows), s)
    }

    fn gesture_choices(&self, rt: &ID2D1RenderTarget, p: &GesturePage, chosen: Does, pressed: Option<PadTarget>) -> Result<()> {
        let (t, s) = (&self.theme, p.scale);
        let down = p.scroll.at.round();
        let up = |r: Rect| Rect { y: r.y - down, ..r };
        for (text, r) in &p.headings {
            self.write(rt, text, Font::Label, Rect { x: r.x + 6.0 * s, ..up(*r) }, 13.0 * s, (t.accent_text, 1.0))?;
        }
        for (does, r) in &p.choices {
            let face = up(*r).inset(3.0 * s);
            let current = *does == chosen;
            self.fill(rt, face, 12.0 * s, if current { t.tonal() } else { t.special })?;
            if pressed == Some(PadTarget::Does(*does)) {
                self.fill(rt, face, 12.0 * s, (t.letter, 0.12))?;
            }
            if current {
                self.stroke(rt, face, 12.0 * s, (t.accent, 1.0), 2.0 * s)?;
            }
            if let Does::Tool(tool) = does {
                self.tool(rt, *tool, face, (t.letter, 1.0), t.legend, s)?;
                continue;
            }
            self.does_icon(rt, *does, Rect { h: face.h * 0.68, ..face }, (t.letter, 1.0), s)?;
            let below = Rect { y: face.y + face.h * 0.60, h: face.h * 0.34, ..face }.inset(1.0 * s);
            self.fitted(rt, does.title(), Font::Word, below, 10.5 * s, (t.legend, 1.0))?;
        }
        Ok(())
    }

    fn does_icon(&self, rt: &ID2D1RenderTarget, does: Does, r: Rect, ink: Ink, s: f32) -> Result<()> {
        match does {
            Does::Nothing => self.write(rt, "\u{E738}", Font::Icon, r, 14.0 * s, ink),
            Does::Click(_) => self.write(rt, "\u{E962}", Font::Icon, r, 18.0 * s, ink),
            Does::Tool(t) => self.tool_icon(rt, t, r, ink, s),
        }
    }

    fn tool_icon(&self, rt: &ID2D1RenderTarget, tool: u8, r: Rect, ink: Ink, s: f32) -> Result<()> {
        let key = &TOOLS[tool as usize].1;
        if matches!(key.action, Action::Control(Control::Mode(_) | Control::Trackpad)) {
            return self.screen_icon(rt, key.action, r, s, ink);
        }
        self.label(rt, key.label, r, if is_icon(key.label) { 18.0 } else { 14.0 } * s, ink)
    }

    /// A button of the action bar with its name underneath.
    fn tool(&self, rt: &ID2D1RenderTarget, tool: u8, r: Rect, ink: Ink, name_hex: u32, s: f32) -> Result<()> {
        let key = &TOOLS[tool as usize].1;
        self.tool_icon(rt, tool, Rect { h: r.h * 0.68, ..r }, ink, s)?;
        let name = key.name.split(" (").next().unwrap_or_default().trim_end_matches(" keyboard");
        let below = Rect { y: r.y + r.h * 0.60, h: r.h * 0.34, ..r }.inset(1.0 * s);
        self.fitted(rt, name, Font::Word, below, 10.5 * s, (name_hex, 1.0))
    }

    // ---- theme editor ----------------------------------------------------

    pub fn paint_editor(&self, rt: &ID2D1RenderTarget, e: &Editor, pressed: Option<EditTarget>) -> Result<()> {
        let (t, s) = (&self.theme, e.scale);
        self.fitted(rt, &e.name, Font::Label, Rect { w: e.title.w * 0.5, ..e.title }, 18.0 * s, (t.letter, 1.0))?;
        for (target, r) in &e.buttons {
            let kind = match target {
                EditTarget::Save => Kind::Filled,
                EditTarget::Delete => Kind::Danger,
                _ => Kind::Outlined,
            };
            self.button(rt, *r, target.title(), kind, pressed == Some(*target), s)?;
        }
        self.sample(rt, e.sample, Theme::of(&e.recipe), s, true)?;
        if e.recipe.legible() < 3.0 {
            let note = Rect { x: e.title.x + e.title.w * 0.5, w: e.title.w * 0.48, ..e.title };
            self.fitted(rt, "The letters are hard to read", Font::Word, note, 14.0 * s, (t.locked, 1.0))?;
        }
        for (part, r) in &e.parts {
            let current = *part == e.part;
            self.fill(rt, *r, 12.0 * s, if current { t.tonal() } else { t.special })?;
            if pressed == Some(EditTarget::Part(*part)) {
                self.fill(rt, *r, 12.0 * s, (t.letter, 0.12))?;
            }
            let dot = Rect::new(r.x + 6.0 * s, r.y, 30.0 * s, r.h);
            self.swatch(rt, dot, self.part_color(e, *part), false, s)?;
            let title = Rect { x: dot.right() + 6.0 * s, w: r.right() - dot.right() - 10.0 * s, ..*r };
            self.fitted(rt, part.title(), Font::Label, title, 14.0 * s, (t.letter, 1.0))?;
            if current {
                self.stroke(rt, *r, 12.0 * s, (t.accent, 1.0), 2.0 * s)?;
            }
        }
        for (style, r) in &e.styles {
            self.chip(rt, *r, style.name(), *style == e.recipe.style, pressed == Some(EditTarget::Style(*style)), s)?;
        }
        for (knob, row, track) in &e.knobs {
            if !e.applies(*knob) {
                continue;
            }
            let label = Rect { w: track.x - row.x - 16.0 * s, ..*row };
            self.fitted(rt, knob.title(), Font::Label, label, 14.0 * s, (t.letter, 0.95))?;
            self.slider(rt, *track, e.value(*knob), &e.track(*knob), pressed == Some(EditTarget::Knob(*knob)), s)?;
            let value = match knob {
                Knob::Hue => format!("{:.0}°", e.value(*knob) * 360.0),
                _ => format!("{:.0}%", e.value(*knob) * 100.0),
            };
            let at = Rect::new(track.right() + 10.0 * s, row.y, row.right() - track.right() - 10.0 * s, row.h);
            self.fitted(rt, &value, Font::Word, at, 13.0 * s, (t.legend, 1.0))?;
        }
        Ok(())
    }

    /// What a part looks like, with whatever is behind it showing through.
    fn part_color(&self, e: &Editor, part: Part) -> u32 {
        let r = &e.recipe;
        match part {
            Part::Background => over(r.background, (0x606060, 1.0)),
            Part::Key => over(r.key, r.background),
            Part::Special => over(r.special, r.background),
            Part::Letter => r.letter,
            Part::Legend => r.legend,
            Part::Accent => r.accent,
        }
    }
}
