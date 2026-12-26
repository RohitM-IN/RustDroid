//! Screen layouts and shared drawing of the system applications. The hardware test clicks these
//! positions.

use rd_ui::theme::Theme;
use rd_ui::{Canvas, Font, Rect};

pub const SCREEN: (u32, u32) = (720, 1440);

/// The background shared by the system screens.
pub fn wallpaper(canvas: &mut Canvas, theme: &Theme) {
    canvas.gradient(theme.top, theme.bottom);
    canvas.glow((660, 160), 520, theme.cool, theme.glow_alpha);
    canvas.glow((20, 760), 480, theme.warm, theme.glow_alpha);
}

/// The wallpaper, drawn once for each theme and copied from then on.
#[derive(Default)]
pub struct Backdrop(Option<(Theme, Canvas)>);

impl Backdrop {
    pub fn paint(&mut self, canvas: &mut Canvas, theme: &Theme) {
        match &self.0 {
            Some((drawn, picture)) if drawn == theme => canvas.clone_from(picture),
            _ => {
                wallpaper(canvas, theme);
                self.0 = Some((*theme, canvas.clone()));
            }
        }
    }
}

/// A panel that lets the wallpaper show through.
pub fn card(canvas: &mut Canvas, theme: &Theme, area: Rect) {
    canvas.shadow(area, 36.0, 24, 40);
    canvas.round(area, 36.0, theme.card, theme.card_alpha);
}

/// Text centred on `x`.
pub fn centred(canvas: &mut Canvas, font: &Font, text: &str, x: u32, y: u32, size: f32, rgb: u32) {
    let left = x.saturating_sub(font.width(text, size) / 2);
    canvas.text(font, text, left, y, size, rgb);
}

/// Time and date in UTC, from seconds since 1970.
pub fn clock(seconds: u64) -> (String, String) {
    const WEEKDAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let days = seconds / 86_400;
    let time = format!("{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60);

    // Howard Hinnant's civil-from-days, for years counted from March.
    let shifted = days + 719_468;
    let of_era = shifted % 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12;

    let weekday = WEEKDAYS[(days % 7) as usize];
    (time, format!("{weekday}, {day} {}", MONTHS[month as usize]))
}

pub mod launcher {
    use super::Rect;

    /// Side of an application icon, at the top centre of its tile.
    pub const ICON: u32 = 120;
    const COLUMNS: usize = 4;
    /// As many as fit above the system bar.
    pub const MOST: usize = 12;

    /// Where the tile of the application at `index` in the list is.
    pub const fn tile(index: usize) -> Rect {
        let (column, row) = ((index % COLUMNS) as u32, (index / COLUMNS) as u32);
        Rect::new(36 + column * 162, 720 + row * 200, 162, 180)
    }

    /// The panel behind `count` tiles.
    pub const fn panel(count: usize) -> Rect {
        let rows = count.div_ceil(COLUMNS) as u32;
        Rect::new(24, 688, 672, rows * 200 + 44)
    }

    pub const fn icon(tile: Rect) -> Rect {
        Rect::new(tile.x + (tile.width - ICON) / 2, tile.y, ICON, ICON)
    }

    pub fn tile_at(x: i32, y: i32, count: usize) -> Option<usize> {
        (0..count.min(MOST)).find(|&i| tile(i).contains(x, y))
    }
}

pub mod dialog {
    use super::Rect;

    pub const CARD: Rect = Rect::new(36, 760, 648, 480);
    pub const ALLOW: Rect = Rect::new(68, 1010, 584, 88);
    pub const DENY: Rect = Rect::new(68, 1114, 584, 88);
}

pub mod settings {
    use super::Rect;

    pub const PERMISSIONS: Rect = Rect::new(36, 1076, 648, 60);
    pub const BACK: Rect = Rect::new(36, 48, 88, 88);
    /// How many permission rows fit on their page.
    pub const ROWS: usize = 8;

    /// Where the permission row at `index` is.
    pub const fn row(index: usize) -> Rect {
        Rect::new(36, 280 + index as u32 * 120, 648, 104)
    }

    pub const DARK: Rect = Rect::new(60, 1222, 300, 80);
    pub const LIGHT: Rect = Rect::new(360, 1222, 300, 80);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_found_by_position() {
        assert_eq!(launcher::tile_at(117, 780, 2), Some(0));
        assert_eq!(launcher::tile_at(279, 780, 2), Some(1));
        assert_eq!(launcher::tile_at(441, 780, 2), None);
        assert_eq!(launcher::tile_at(117, 980, 6), Some(4));
        let last = launcher::panel(launcher::MOST);
        assert!(last.y + last.height <= SCREEN.1 - 72);
    }

    #[test]
    fn the_clock_reads_the_calendar() {
        assert_eq!(clock(0), ("00:00".into(), "Thursday, 1 January".into()));
        // A leap day, 2028-02-29 13:05 UTC.
        assert_eq!(
            clock(1_835_442_300),
            ("13:05".into(), "Tuesday, 29 February".into())
        );
    }
}
