//! The looks there are to choose from.

use rd_ui::icons::Pack;
use rd_ui::theme::{HomeStyle, Theme};

/// Ready-made themes: colours, icons and home screen together.
const PRESETS: [(&str, bool, Pack, HomeStyle); 4] = [
    ("Midnight", false, Pack::Orbit, HomeStyle::Ribbon),
    ("Daylight", true, Pack::Orbit, HomeStyle::Horizon),
    ("Neon", false, Pack::Comet, HomeStyle::Dial),
    ("Paper", true, Pack::Mono, HomeStyle::Split),
];

pub fn presets() -> [(&'static str, Theme); 4] {
    PRESETS.map(|(name, light, pack, style)| (name, Theme::new(light, pack).with_style(style)))
}

/// `now` with another icon pack.
pub fn with_pack(now: Theme, pack: Pack) -> Theme {
    Theme::new(now.is_light(), pack).with_style(now.style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_ui::theme::DARK;

    #[test]
    fn choosing_one_part_keeps_the_others() {
        assert_eq!(presets()[0].1, DARK);
        let now = Theme::new(true, Pack::Line).with_style(HomeStyle::Dial);
        let other = with_pack(now, Pack::Mono);
        assert_eq!(
            (other.is_light(), other.pack, other.style),
            (true, Pack::Mono, HomeStyle::Dial)
        );
    }
}
