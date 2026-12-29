//! What an application draws on.

use crate::{Canvas, Fonts, Rect, Theme, WIDTH};

/// What an application draws on. Call methods of `canvas` for anything not offered here.
pub struct Screen<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
}

impl Screen<'_> {
    pub fn title(&mut self, text: &str) {
        self.canvas
            .text(&self.fonts.semibold, text, 40, 66, 48.0, self.theme.text);
    }

    pub fn card(&mut self, area: Rect) {
        let theme = self.theme;
        self.canvas.round(area, 36.0, theme.card, theme.card_alpha);
    }

    /// One line in the text colour, centred across the screen.
    pub fn centred(&mut self, text: &str, y: u32, size: f32) {
        let x = WIDTH.saturating_sub(self.fonts.semibold.width(text, size)) / 2;
        self.canvas
            .text(&self.fonts.semibold, text, x, y, size, self.theme.text);
    }

    /// A box holding one line of text, showing `hint` while empty. A cursor follows the text
    /// of the one being typed in.
    pub fn field(&mut self, area: Rect, text: &str, hint: &str, typing: bool) {
        self.card(area);
        let font = &self.fonts.regular;
        let y = area.y + area.height.saturating_sub(38) / 2;
        let room = area.width.saturating_sub(64);
        // The end of a long line, where the typing is.
        let mut shown = text;
        while font.width(shown, 32.0) > room {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str();
        }
        if text.is_empty() {
            self.canvas
                .text(font, hint, area.x + 32, y, 32.0, self.theme.muted);
        } else {
            self.canvas
                .text(font, shown, area.x + 32, y, 32.0, self.theme.text);
        }
        if typing {
            let x = area.x + 32 + font.width(shown, 32.0) + 2;
            self.canvas.fill(Rect::new(x, y, 3, 40), self.theme.accent);
        }
    }

    /// A button with its label in the middle. Test taps with `area.contains(x, y)`.
    pub fn button(&mut self, area: Rect, label: &str) {
        let theme = self.theme;
        self.canvas
            .round(area, area.height as f32 / 2.0, theme.accent, 255);
        let font = &self.fonts.semibold;
        let x = area.x + area.width.saturating_sub(font.width(label, 30.0)) / 2;
        let y = area.y + area.height.saturating_sub(36) / 2;
        self.canvas.text(font, label, x, y, 30.0, theme.on_accent);
    }
}
