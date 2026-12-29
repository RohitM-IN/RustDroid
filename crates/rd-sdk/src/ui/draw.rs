//! What each part looks like.

use super::{Align, Backing, Kind, Tone, View, slider_on};
use crate::{Font, Rect, Screen, wrap};

/// The smallest a label is made to fit.
const SMALLEST: f32 = 20.0;
const EDITED: f32 = 32.0;
const DANGER: u32 = 0xE5_484D;
const LINE: u32 = 48;

/// The size at which `text` fits in `width`, and the text, cut short if no size does.
fn fit(font: &Font, text: &str, mut size: f32, width: u32, shrink: bool) -> (f32, String) {
    while shrink && font.width(text, size) > width && size > SMALLEST {
        size -= 2.0;
    }
    if font.width(text, size) <= width {
        return (size, text.into());
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), size) > width {}
    (size, format!("{cut}…"))
}

impl Screen<'_> {
    /// Draws a screen described with the toolkit, filling what the application has.
    pub fn show<M>(&mut self, view: &View<M>) {
        for (area, part) in view.places(crate::area()) {
            if part.dim {
                self.canvas.veil(area, 48.0, 140);
            }
            match part.backing {
                Backing::None => {}
                Backing::Card => self.card(area),
                Backing::Raised => {
                    let theme = self.theme;
                    self.canvas.shadow(area, 48.0, 48, 110);
                    self.canvas.round(area, 48.0, theme.bottom, 255);
                    self.canvas.round(area, 48.0, theme.card, theme.card_alpha);
                }
            }
            self.part(area, &part.kind);
        }
    }

    fn part<M>(&mut self, area: Rect, kind: &Kind<M>) {
        let (theme, fonts) = (self.theme, self.fonts);
        match kind {
            Kind::Label {
                text,
                size,
                strong,
                muted,
                tone,
                align,
                shrink,
            } => {
                let font = if *strong {
                    &fonts.semibold
                } else {
                    &fonts.regular
                };
                let (size, text) = fit(font, text, *size, area.width, *shrink);
                let spare = area.width.saturating_sub(font.width(&text, size));
                let x = area.x
                    + match align {
                        Align::Start => 0,
                        Align::Middle => spare / 2,
                        Align::End => spare,
                    };
                let colour = match tone {
                    Tone::Danger => DANGER,
                    _ if *muted => theme.muted,
                    _ => theme.text,
                };
                self.canvas.text(font, &text, x, area.y, size, colour);
            }
            Kind::Button(label, tone) => {
                let (fill, alpha, ink) = match tone {
                    Tone::Usual => (theme.accent, 255, theme.on_accent),
                    Tone::Quiet => (theme.muted, 45, theme.text),
                    Tone::Danger => (DANGER, 255, 0xFF_FFFF),
                };
                let radius = area.height as f32 / 2.0;
                self.canvas.round(area, radius, fill, alpha);
                let font = &fonts.semibold;
                let room = area.width.saturating_sub(16);
                let (size, label) = fit(font, label, 30.0, room, false);
                let x = area.x + area.width.saturating_sub(font.width(&label, size)) / 2;
                let y = area.y + area.height.saturating_sub(36) / 2;
                self.canvas.text(font, &label, x, y, size, ink);
            }
            Kind::Field { text, hint, typing } => self.field(area, text, hint, *typing),
            Kind::Bar { done, knob } => {
                slider_on(self.canvas, theme, area, *done, theme.accent, *knob);
            }
            Kind::Picture(picture) => picture.draw(self.canvas, area),
            Kind::Key { label, accent } => {
                let (fill, alpha, ink) = if *accent {
                    (theme.accent, 255, theme.on_accent)
                } else {
                    (theme.card, theme.card_alpha, theme.text)
                };
                self.canvas.round(area, 48.0, fill, alpha);
                let font = &fonts.semibold;
                let x = area.x + area.width.saturating_sub(font.width(label, 48.0)) / 2;
                let y = area.y + area.height.saturating_sub(60) / 2;
                self.canvas.text(font, label, x, y, 48.0, ink);
            }
            Kind::Editor(text) => {
                self.card(area);
                let font = &fonts.regular;
                let width = area.width.saturating_sub(64);
                let lines = wrap(text, width, |line| font.width(line, EDITED));
                // The end, where the typing is.
                let room = (area.height.saturating_sub(48) / LINE) as usize;
                let shown = &lines[lines.len().saturating_sub(room)..];
                let x = area.x + 32;
                for (y, line) in (area.y + 24..).step_by(LINE as usize).zip(shown) {
                    self.canvas.text(font, line, x, y, EDITED, theme.text);
                }
                let last = shown.last().map_or("", String::as_str);
                let y = area.y + 24 + (shown.len() as u32).saturating_sub(1) * LINE;
                let cursor = Rect::new(x + font.width(last, EDITED) + 2, y, 3, 40);
                self.canvas.fill(cursor, theme.accent);
            }
            Kind::Space | Kind::Column(..) | Kind::Row(..) | Kind::List { .. } => {}
        }
    }
}
