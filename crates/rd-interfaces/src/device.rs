//! What this model of device is like. The image carries one profile for its model, where
//! applications can read it too.

use std::sync::OnceLock;

pub const PATH: &str = "/usr/share/rustdroid/device.conf";

/// The screen of this model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    /// In pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels to a unit of the design system.
    pub scale: f32,
    /// Heights of the status bar, the Home bar and the keyboard, in units.
    pub status_bar: u32,
    pub home_bar: u32,
    pub keyboard: u32,
}

impl Default for Profile {
    /// For a build run outside an image, such as a test.
    fn default() -> Self {
        Self {
            width: 720,
            height: 1440,
            scale: 2.0,
            status_bar: 22,
            home_bar: 36,
            keyboard: 200,
        }
    }
}

impl Profile {
    /// Reads `key = value` lines. What is absent or unreadable stays as by default.
    pub fn parse(text: &str) -> Self {
        let mut profile = Self::default();
        let lines = text.lines().map(str::trim);
        for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (key, value) = line.split_once('=').unwrap_or((line, ""));
            let value = value.trim();
            let number = value.parse::<u32>().ok().filter(|&n| n > 0);
            let read = match key.trim() {
                "screen.width" => number.map(|n| profile.width = n),
                "screen.height" => number.map(|n| profile.height = n),
                "bar.status" => number.map(|n| profile.status_bar = n),
                "bar.home" => number.map(|n| profile.home_bar = n),
                "keyboard.height" => number.map(|n| profile.keyboard = n),
                "screen.scale" => value
                    .parse::<f32>()
                    .ok()
                    .filter(|n| n.is_finite() && *n > 0.0)
                    .map(|n| profile.scale = n),
                _ => None,
            };
            if read.is_none() {
                eprintln!("[DEVICE] ignored: {line}");
            }
        }
        profile
    }
}

/// The profile of the device this is running on, read once.
pub fn profile() -> &'static Profile {
    static PROFILE: OnceLock<Profile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        std::fs::read_to_string(PATH).map_or_else(|_| Profile::default(), |t| Profile::parse(&t))
    })
}

/// A length drawn for two pixels to a unit, as it is on this device.
pub fn sizedf(pixels: f32) -> f32 {
    pixels * profile().scale / 2.0
}

/// [`sizedf`], to the nearest pixel.
pub fn sized(pixels: u32) -> u32 {
    sizedf(pixels as f32).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_read_is_left_as_by_default() {
        let profile = Profile::parse("# A phone\nscreen.width = 1080\nscreen.scale = none\n");
        assert_eq!(profile.width, 1080);
        assert_eq!(profile.scale, Profile::default().scale);
    }
}
