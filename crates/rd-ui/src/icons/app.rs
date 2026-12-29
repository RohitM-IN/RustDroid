//! What stands for one application.

use super::Glyph;

/// For initials.
pub(super) const COLOURS: [u32; 6] = [
    0xD9_5B35, 0x2F_9E6B, 0x2F_7DD1, 0xC2_417A, 0x7C_5CD6, 0x3B_8C8C,
];

/// What stands for one application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppIcon {
    /// Its initial is drawn without one.
    pub glyph: Option<Glyph>,
    pub colour: u32,
}

impl AppIcon {
    /// For the application `id`, whose manifest names `icon`, which may be empty.
    pub fn of(id: &str, icon: &str) -> Self {
        let glyph = Glyph::named(icon);
        let colour = glyph.map_or_else(
            || COLOURS[id.bytes().map(usize::from).sum::<usize>() % COLOURS.len()],
            Glyph::colour,
        );
        Self { glyph, colour }
    }
}
