//! How each control is painted. A look changes what it likes.

use super::brush::Brush;
use super::brush::cut;
use super::style::Design;
use super::style::Tone;
use crate::Rect;
use rd_interfaces::device::sized;
use rd_interfaces::device::sizedf;
use std::ops::Range;

pub trait Skin: Sync {
    fn design(&self) -> &'static Design {
        &Design::STANDARD
    }

    /// What holds a group of things.
    fn card(&self, brush: &mut Brush, area: Rect) {
        let theme = brush.theme;
        let radius = sizedf(self.design().card_radius);
        brush
            .canvas
            .round(area, radius, theme.card, theme.card_alpha);
    }

    /// Laid over a control while a finger is on it.
    fn pressed(&self, brush: &mut Brush, area: Rect) {
        let (text, radius) = (brush.theme.text, sizedf(self.design().card_radius));
        brush.canvas.round(area, radius, text, 28);
    }

    /// The one chosen of several.
    fn radio(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        let radius = area.width / 2;
        let ring = if on { theme.accent } else { theme.muted };
        brush.canvas.circle(x, y, radius, ring);
        brush
            .canvas
            .circle(x, y, radius.saturating_sub(4), theme.bottom);
        if on {
            brush.canvas.circle(x, y, radius / 2, theme.accent);
        }
    }

    /// What comes up over a screen.
    fn panel(&self, brush: &mut Brush, area: Rect) {
        let (theme, radius) = (brush.theme, sizedf(self.design().panel_radius));
        brush.canvas.shadow(area, radius, sized(48), 110);
        brush.canvas.round(area, radius, theme.bottom, 255);
        brush
            .canvas
            .round(area, radius, theme.card, theme.card_alpha);
    }

    /// Darkens everything but `area`.
    fn dim(&self, brush: &mut Brush, area: Rect) {
        let design = self.design();
        brush
            .canvas
            .veil(area, sizedf(design.panel_radius), design.dim);
    }

    fn button(&self, brush: &mut Brush, area: Rect, label: &str, tone: Tone) {
        let theme = brush.theme;
        let (fill, alpha, ink) = match tone {
            Tone::Usual => (theme.accent, 255, theme.on_accent),
            Tone::Quiet => (theme.muted, 45, theme.text),
            Tone::Danger => (theme.danger, 255, theme.on_danger),
        };
        let radius = area.height as f32 / 2.0;
        brush.canvas.round(area, radius, fill, alpha);
        let font = &brush.fonts.semibold;
        let size = sizedf(self.design().action);
        let label = cut(font, label, size, area.width.saturating_sub(sized(16)));
        let x = area.x + area.width.saturating_sub(font.width(&label, size)) / 2;
        let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
        brush.canvas.text(font, &label, x, y, size, ink);
    }

    /// A large button of a number pad.
    fn key(&self, brush: &mut Brush, area: Rect, label: &str, accent: bool) {
        let theme = brush.theme;
        let (fill, alpha, ink) = if accent {
            (theme.accent, 255, theme.on_accent)
        } else {
            (theme.card, theme.card_alpha, theme.text)
        };
        brush
            .canvas
            .round(area, sizedf(self.design().key_radius), fill, alpha);
        let font = &brush.fonts.semibold;
        let size = sizedf(self.design().title);
        let x = area.x + area.width.saturating_sub(font.width(label, size)) / 2;
        let y = area.y + area.height.saturating_sub((size * 1.25) as u32) / 2;
        brush.canvas.text(font, label, x, y, size, ink);
    }

    /// Where typing goes on.
    fn cursor(&self, brush: &mut Brush, x: u32, y: u32) {
        let accent = brush.theme.accent;
        brush
            .canvas
            .fill(Rect::new(x, y, sized(3), sized(40)), accent);
    }

    /// A box holding one line of text, showing `hint` while empty.
    fn field(&self, brush: &mut Brush, area: Rect, text: &str, hint: &str, typing: bool) {
        self.field_at(brush, area, text, hint, typing.then_some(text.len()), 0..0);
    }

    /// A [`Skin::field`] with its cursor before the byte `caret` of `text`, if typed into.
    fn field_at(
        &self,
        brush: &mut Brush,
        area: Rect,
        text: &str,
        hint: &str,
        caret: Option<usize>,
        picked: Range<usize>,
    ) {
        self.card(brush, area);
        let theme = brush.theme;
        let font = &brush.fonts.regular;
        let size = sizedf(self.design().body);
        let x = area.x + field_inset();
        let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
        let room = area.width.saturating_sub(field_inset() * 2);
        let at = caret.unwrap_or(text.len());
        let window = field_window(text, at, room, |t| font.width(t, size));
        let shown = &text[window.clone()];
        let (words, ink) = if text.is_empty() {
            (hint, theme.muted)
        } else {
            (shown, theme.text)
        };
        // What is selected of what shows is marked behind it.
        let from = picked.start.clamp(window.start, window.end);
        let to = picked.end.clamp(from, window.end);
        if to > from {
            let left = x + font.width(&text[window.start..from], size);
            let wide = font.width(&text[from..to], size);
            let mark = Rect::new(left, y, wide, sized(40));
            brush.canvas.round(mark, 0.0, theme.accent, 90);
            // A handle under each end that shows, to drag it by.
            for (end, x) in [(picked.start, left), (picked.end, left + wide)] {
                if (window.start..=window.end).contains(&end) {
                    brush
                        .canvas
                        .circle(x, y + sized(46), sized(7), theme.accent);
                }
            }
        }
        brush.canvas.text(font, words, x, y, size, ink);
        if caret.is_some() {
            let before = &text[window.start..at];
            self.cursor(brush, x + font.width(before, size) + 2, y);
        }
    }

    /// Something on or off: filled when on, and only outlined when off.
    fn switch(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        let knob = area.height / 2;
        let radius = area.height as f32 / 2.0;
        let line = (area.height / 10).max(2);
        let inner = knob.saturating_sub(line * 2);
        if on {
            brush.canvas.round(area, radius, theme.accent, 255);
            let x = area.x + area.width - knob;
            brush
                .canvas
                .circle(x, area.y + knob, inner + line / 2, theme.on_accent);
            return;
        }
        brush.canvas.round(area, radius, theme.muted, 170);
        let within = Rect::new(
            area.x + line,
            area.y + line,
            area.width.saturating_sub(line * 2),
            area.height.saturating_sub(line * 2),
        );
        let round = within.height as f32 / 2.0;
        brush.canvas.round(within, round, theme.bottom, 255);
        let x = area.x + knob;
        brush
            .canvas
            .circle(x, area.y + knob, inner + line, theme.muted);
        brush.canvas.circle(x, area.y + knob, inner, theme.bottom);
    }

    /// Something chosen or not, among others that may be.
    fn checkbox(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        if on {
            brush.canvas.round(area, sizedf(8.0), theme.accent, 255);
            let inner = Rect::new(
                area.x + area.width / 4,
                area.y + area.height / 4,
                area.width / 2,
                area.height / 2,
            );
            brush.canvas.round(inner, sizedf(4.0), theme.on_accent, 255);
        } else {
            brush.canvas.round(area, sizedf(8.0), theme.muted, 90);
        }
    }

    /// A track filled `done` out of 1000 in `colour`, with a knob of radius `knob`, if any.
    fn bar(&self, brush: &mut Brush, area: Rect, done: u32, colour: u32, knob: u32) {
        let text = brush.theme.text;
        let filled = area.width * done.min(1000) / 1000;
        let radius = area.height as f32 / 2.0;
        brush.canvas.round(area, radius, text, 40);
        if filled > 0 {
            let part = Rect::new(area.x, area.y, filled.max(area.height), area.height);
            brush.canvas.round(part, radius, colour, 255);
        }
        if knob > 0 {
            let middle = area.y + area.height / 2;
            brush.canvas.circle(area.x + filled, middle, knob, colour);
        }
    }
}

/// How far in from the edge a field's text begins.
pub fn field_inset() -> u32 {
    sized(32)
}

/// The part of a field's one line that shows in `room`, so that the cursor before the byte
/// `caret` does.
pub fn field_window(
    text: &str,
    caret: usize,
    room: u32,
    width: impl Fn(&str) -> u32,
) -> Range<usize> {
    let mut start = 0;
    while width(&text[start..caret]) > room {
        start += text[start..].chars().next().map_or(1, char::len_utf8);
    }
    let mut end = text.len();
    while end > caret && width(&text[start..end]) > room {
        end -= text[..end].chars().next_back().map_or(1, char::len_utf8);
    }
    start..end
}
