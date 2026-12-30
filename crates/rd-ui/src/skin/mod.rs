//! How controls are shaped and painted, apart from their colours, which are the [`crate::theme::Theme`]'s.
//!
//! - [`Design`] holds the figures: corner shapes and text sizes.
//! - [`Skin`] paints each control. Every method has a default, so a new look overrides only what
//!   it changes.
//! - [`Look`] names the looks there are.
//!
//! **A new look** is a type that implements [`Skin`], and one line each in [`Look`] and
//! [`Look::skin`]. No application changes.

mod brush;
mod controls;
mod style;

pub use brush::Brush;
pub use controls::{Skin, field_inset, field_window};
pub use style::{Design, TextStyle, Tone};

struct Standard;

impl Skin for Standard {}

/// The standard look with larger text.
struct Large;

impl Skin for Large {
    fn design(&self) -> &'static Design {
        &Design::LARGE
    }
}

/// The looks there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Look {
    #[default]
    Standard,
    Large,
}

impl Look {
    pub fn skin(self) -> &'static dyn Skin {
        match self {
            Self::Standard => &Standard,
            Self::Large => &Large,
        }
    }
}
