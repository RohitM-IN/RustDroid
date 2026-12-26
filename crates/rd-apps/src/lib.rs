//! Screen layouts of the system applications. The hardware test clicks these positions.

use rd_ui::Rect;

pub const SCREEN: (u32, u32) = (1280, 800);

/// Home screen background for each value of the `ui.theme` setting.
pub fn theme_colour(theme: Option<&str>) -> u32 {
    match theme {
        Some("dark") => 0x20_2830,
        _ => 0x33_6699,
    }
}

pub mod launcher {
    use super::Rect;

    /// Name of the application each tile opens, its label and its area.
    pub const TILES: [(&str, &str, Rect); 2] = [
        ("settings", "Settings", Rect::new(40, 120, 240, 160)),
        ("demo", "Demo", Rect::new(320, 120, 240, 160)),
    ];

    pub fn tile_at(x: i32, y: i32) -> Option<&'static str> {
        TILES
            .iter()
            .find(|(_, _, area)| area.contains(x, y))
            .map(|(name, _, _)| *name)
    }
}

pub mod settings {
    use super::Rect;

    pub const BACK: Rect = Rect::new(40, 30, 160, 60);
    pub const THEME: Rect = Rect::new(40, 600, 320, 70);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_found_by_position() {
        assert_eq!(launcher::tile_at(160, 200), Some("settings"));
        assert_eq!(launcher::tile_at(440, 200), Some("demo"));
        assert_eq!(launcher::tile_at(300, 200), None);
    }
}
