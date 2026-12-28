//! For the system's screens: the notifications there are, and the card that shows one.

use crate::{Canvas, Fonts, Rect, theme::Theme};
use rd_interfaces::notifications::Notification;

/// How tall a card is, and how far one is below the one before.
pub const CARD: u32 = 128;
pub const STEP: u32 = 144;

/// `text`, cut short with an ellipsis if it is wider than `most`.
fn fitted(font: &crate::Font, text: &str, size: f32, most: u32) -> String {
    if font.width(text, size) <= most {
        return text.to_owned();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() && font.width(&format!("{short}..."), size) > most {}
    format!("{short}...")
}

/// A card in `area`, leaving `clear` pixels free at its right.
pub fn card(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    area: Rect,
    clear: u32,
    notice: &Notification,
) {
    canvas.round(area, 40.0, theme.card, theme.card_alpha);
    let (x, most) = (area.x + 32, area.width.saturating_sub(64 + clear));
    let lines = [
        (&fonts.regular, &notice.name, 18, 22.0, theme.muted),
        (&fonts.semibold, &notice.title, 48, 28.0, theme.text),
        (&fonts.regular, &notice.text, 88, 22.0, theme.muted),
    ];
    for (font, text, down, size, colour) in lines {
        let text = fitted(font, text, size, most);
        canvas.text(font, &text, x, area.y + down, size, colour);
    }
}

/// What the notification service has, asked again only when it says it has changed.
#[cfg(target_os = "linux")]
#[derive(Default)]
pub struct Notices {
    watch: rd_service::Watch<rd_interfaces::notifications::Watch>,
    seen: Option<u64>,
    /// Newest first.
    pub list: Vec<Notification>,
}

#[cfg(target_os = "linux")]
impl Notices {
    /// Looks without waiting. `true` if the list differs.
    pub fn refresh(&mut self) -> bool {
        use rd_interfaces::notifications::{List, NAME};
        let version = self.watch.version();
        if version == self.seen {
            return false;
        }
        let found =
            rd_service::connect(NAME).and_then(|mut service| Ok(service.invoke::<List>(&())?));
        let Ok(found) = found else { return false };
        self.seen = version;
        let differs = found != self.list;
        self.list = found;
        differs
    }
}
