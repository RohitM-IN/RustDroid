//! The colours of Settings, taken from the system's theme.

use rd_ui::theme::Theme;

/// The colours of Settings: flat surfaces on a flat page.
#[derive(Clone, Copy)]
pub(super) struct Colours {
    pub(super) page: u32,
    pub(super) card: u32,
    pub(super) pressed: u32,
    pub(super) theme: Theme,
}

/// `over` on `under`, `alpha` out of 255.
fn mix(under: u32, over: u32, alpha: u8) -> u32 {
    let (under, over) = (under.to_le_bytes(), over.to_le_bytes());
    let alpha = u32::from(alpha);
    let channel =
        |i: usize| ((u32::from(under[i]) * (255 - alpha) + u32::from(over[i]) * alpha) / 255) as u8;
    u32::from_le_bytes([channel(0), channel(1), channel(2), 0])
}

impl Colours {
    pub(super) fn of(theme: Theme) -> Self {
        let card = mix(theme.bottom, theme.card, theme.card_alpha);
        Self {
            page: theme.bottom,
            card,
            pressed: mix(card, theme.text, 28),
            theme,
        }
    }
}
