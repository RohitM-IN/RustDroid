//! What each part looks like.

use super::{Align, Backing, Kind, Tone, View};
use crate::{Font, Rect, Screen, wrap};
use rd_interfaces::device::{sized, sizedf};

/// The smallest a label is made to fit.
const SMALLEST: f32 = 20.0;
const LINE: u32 = 48;

/// The size at which `text` fits in `width`, and the text, cut short if no size does.
fn fit(font: &Font, text: &str, mut size: f32, width: u32, shrink: bool) -> (f32, String) {
    while shrink && font.width(text, size) > width && size > sizedf(SMALLEST) {
        size -= sizedf(2.0);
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
            let skin = self.skin();
            if part.dim {
                skin.dim(&mut self.brush(), area);
            }
            match part.backing {
                Backing::None => {}
                Backing::Card => skin.card(&mut self.brush(), area),
                Backing::Raised => skin.panel(&mut self.brush(), area),
            }
            self.part(area, &part.kind);
        }
    }

    fn part<M>(&mut self, area: Rect, kind: &Kind<M>) {
        let (theme, fonts, skin) = (self.theme, self.fonts, self.skin());
        match kind {
            Kind::Label {
                text,
                style,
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
                let (size, text) = fit(
                    font,
                    text,
                    sizedf(skin.design().size(*style)),
                    area.width,
                    *shrink,
                );
                let spare = area.width.saturating_sub(font.width(&text, size));
                let x = area.x
                    + match align {
                        Align::Start => 0,
                        Align::Middle => spare / 2,
                        Align::End => spare,
                    };
                let colour = match tone {
                    Tone::Danger => theme.danger,
                    _ if *muted => theme.muted,
                    _ => theme.text,
                };
                self.canvas.text(font, &text, x, area.y, size, colour);
            }
            Kind::Button(label, tone) => skin.button(&mut self.brush(), area, label, *tone),
            Kind::Key { label, accent } => skin.key(&mut self.brush(), area, label, *accent),
            Kind::Field { text, hint, typing } => {
                skin.field(&mut self.brush(), area, text, hint, *typing);
            }
            Kind::Bar { done, knob } => {
                skin.bar(&mut self.brush(), area, *done, theme.accent, sized(*knob));
            }
            Kind::Picture(picture) => picture.draw(self.canvas, area),
            Kind::Editor(text) => {
                self.card(area);
                let size = sizedf(skin.design().body);
                let font = &fonts.regular;
                let width = area.width.saturating_sub(sized(64));
                let lines = wrap(text, width, |line| font.width(line, size));
                // The end, where the typing is.
                let room = (area.height.saturating_sub(sized(48)) / sized(LINE)) as usize;
                let shown = &lines[lines.len().saturating_sub(room)..];
                let x = area.x + sized(32);
                for (y, line) in (area.y + sized(24)..)
                    .step_by(sized(LINE) as usize)
                    .zip(shown)
                {
                    self.canvas.text(font, line, x, y, size, theme.text);
                }
                let last = shown.last().map_or("", String::as_str);
                let y = area.y + sized(24) + (shown.len() as u32).saturating_sub(1) * sized(LINE);
                let after = x + font.width(last, size) + 2;
                skin.cursor(&mut self.brush(), after, y);
            }
            Kind::Space | Kind::Column(..) | Kind::Row(..) | Kind::List { .. } => {}
        }
    }
}
