//! For the system's screens: the notifications there are, and the card that shows one.

use crate::{Canvas, Fonts, Rect, theme::Theme};
use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::notifications::Notification;

/// How tall a card is, and how far one is below the one before.
pub fn card_height() -> u32 {
    sized(128)
}
pub fn card_step() -> u32 {
    sized(144)
}
/// How tall the row of buttons under a notification is.
fn buttons() -> u32 {
    sized(76)
}

/// How tall a notification's card is with its buttons.
pub fn full_height(notice: &Notification) -> u32 {
    card_height()
        + if notice.actions.is_empty() {
            0
        } else {
            buttons()
        }
}

/// Where the button at this place is on a card in `area` with `count` of them.
pub fn button(area: Rect, count: usize, at: usize) -> Rect {
    let count = count.max(1) as u32;
    let width = area.width.saturating_sub(sized(48)) / count;
    Rect::new(
        area.x + sized(24) + at as u32 * width,
        area.y + card_height(),
        width.saturating_sub(sized(12)),
        sized(60),
    )
}

/// `text`, cut short with an ellipsis if it is wider than `most`.
pub(crate) fn fitted(font: &crate::Font, text: &str, size: f32, most: u32) -> String {
    if font.width(text, size) <= most {
        return text.to_owned();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() && font.width(&format!("{short}..."), size) > most {}
    format!("{short}...")
}

/// A card in `area`, leaving `clear` pixels free at its right. Its buttons are drawn if
/// `area` is [`full_height`].
pub fn card(
    canvas: &mut Canvas,
    fonts: &Fonts,
    theme: &Theme,
    area: Rect,
    clear: u32,
    notice: &Notification,
) {
    canvas.round(area, sizedf(40.0), theme.card, theme.card_alpha);
    let (x, most) = (
        area.x + sized(32),
        area.width.saturating_sub(sized(64) + clear),
    );
    let lines = [
        (
            &fonts.regular,
            &notice.name,
            sized(18),
            sizedf(22.0),
            theme.muted,
        ),
        (
            &fonts.semibold,
            &notice.title,
            sized(48),
            sizedf(28.0),
            theme.text,
        ),
        (
            &fonts.regular,
            &notice.text,
            sized(88),
            sizedf(22.0),
            theme.muted,
        ),
    ];
    for (font, text, down, size, colour) in lines {
        let text = fitted(font, text, size, most);
        canvas.text(font, &text, x, area.y + down, size, colour);
    }
    if area.height >= full_height(notice) {
        for (at, label) in notice.actions.iter().enumerate() {
            let place = button(area, notice.actions.len(), at);
            let size = sizedf(24.0);
            let label = fitted(&fonts.semibold, label, size, place.width);
            let middle = place.x + place.width / 2;
            canvas.round(place, sizedf(30.0), theme.muted, 40);
            let top = place.y + sized(14);
            crate::centred(
                canvas,
                &fonts.semibold,
                &label,
                middle,
                top,
                size,
                theme.accent,
            );
        }
    }
    if let Some(percent) = notice.progress {
        let track = Rect::new(x, area.y + sized(116), most, sized(6));
        let done = most * u32::from(percent.min(100)) / 100;
        canvas.round(track, sizedf(3.0), theme.muted, 60);
        if done > 0 {
            let done = Rect::new(track.x, track.y, done, track.height);
            canvas.round(done, sizedf(3.0), theme.accent, 255);
        }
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
