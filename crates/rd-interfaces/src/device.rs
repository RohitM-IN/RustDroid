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
}

impl Default for Profile {
    /// For a build run outside an image, such as a test.
    fn default() -> Self {
        Self {
            width: 720,
            height: 1440,
            scale: 2.0,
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
            let pixels = value.parse::<u32>().ok().filter(|&n| n > 0);
            let read = match key.trim() {
                "screen.width" => pixels.map(|n| profile.width = n),
                "screen.height" => pixels.map(|n| profile.height = n),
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
