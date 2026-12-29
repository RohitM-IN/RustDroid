//! What an application draws on.

use crate::ui::{TextStyle, Tone};
use crate::{Canvas, Fonts, Rect, Theme};
use rd_interfaces::device::{sized, sizedf};
use rd_ui::skin::{Brush, Skin};

/// What an application draws on. Call methods of `canvas` for anything not offered here.
pub struct Screen<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
}

impl Screen<'_> {
    /// How the theme's look shapes and paints controls.
    pub(crate) fn skin(&self) -> &'static dyn Skin {
        self.theme.look.skin()
    }

    pub(crate) fn brush(&mut self) -> Brush<'_> {
        Brush {
            canvas: self.canvas,
            fonts: self.fonts,
            theme: self.theme,
        }
    }

    pub fn title(&mut self, text: &str) {
        let size = sizedf(self.skin().design().size(TextStyle::Title));
        self.canvas.text(
            &self.fonts.semibold,
            text,
            sized(40),
            sized(66),
            size,
            self.theme.text,
        );
    }

    pub fn card(&mut self, area: Rect) {
        self.skin().card(&mut self.brush(), area);
    }

    /// One line in the text colour, centred across the screen.
    pub fn centred(&mut self, text: &str, y: u32, size: f32) {
        let x = crate::area()
            .width
            .saturating_sub(self.fonts.semibold.width(text, size))
            / 2;
        self.canvas
            .text(&self.fonts.semibold, text, x, y, size, self.theme.text);
    }

    /// A box holding one line of text, showing `hint` while empty. A cursor follows the text
    /// of the one being typed in.
    pub fn field(&mut self, area: Rect, text: &str, hint: &str, typing: bool) {
        self.skin()
            .field(&mut self.brush(), area, text, hint, typing);
    }

    /// A button with its label in the middle. Test taps with `area.contains(x, y)`.
    pub fn button(&mut self, area: Rect, label: &str) {
        self.skin()
            .button(&mut self.brush(), area, label, Tone::Usual);
    }
}
