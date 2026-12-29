//! How wide text is, which decides where it breaks and so how tall things are.

use super::TextStyle;
use crate::Fonts;
use rd_ui::skin::Look;

/// The width of text in pixels. Laying out asks it, so that drawing and touch agree.
pub trait Measure {
    fn width(&self, text: &str, style: TextStyle, strong: bool) -> u32;
}

/// Measures with the system's fonts, in the sizes of a look.
pub struct Ruler<'a> {
    pub fonts: &'a Fonts,
    pub look: Look,
}

impl Measure for Ruler<'_> {
    fn width(&self, text: &str, style: TextStyle, strong: bool) -> u32 {
        let font = if strong {
            &self.fonts.semibold
        } else {
            &self.fonts.regular
        };
        // The look's sizes are for two pixels to a unit.
        let size = crate::sizedf(self.look.skin().design().size(style));
        font.width(text, size)
    }
}
