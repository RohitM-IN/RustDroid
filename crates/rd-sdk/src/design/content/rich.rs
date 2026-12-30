//! Symbol buttons, and text of more than one style.

use crate::design::{Block, Icon, Image, Page};

/// A run of a [`Page::rich`] paragraph.
#[derive(Debug, Clone)]
pub struct Piece<M> {
    pub(crate) text: String,
    pub(crate) strong: bool,
    pub(crate) muted: bool,
    /// What tapping it gives; such a piece is in the accent colour.
    pub(crate) tap: Option<M>,
    /// Shown in place of words, as tall as a line.
    pub(crate) picture: Option<Image>,
}

impl<M> Piece<M> {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            strong: false,
            muted: false,
            tap: None,
            picture: None,
        }
    }

    /// A small picture among the words.
    pub fn picture(picture: Image) -> Self {
        Self {
            picture: Some(picture),
            ..Self::new("")
        }
    }

    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    pub fn link(mut self, message: M) -> Self {
        self.tap = Some(message);
        self
    }
}

impl<M> Page<M> {
    /// A button that is a symbol alone, as large as it needs. `name` says what it does, and
    /// shows while a finger rests on it.
    pub fn icon(self, icon: Icon, name: impl Into<String>, message: M) -> Self {
        self.block(Block::Icon {
            icon,
            name: name.into(),
            message,
        })
        .weight(0)
    }

    /// A paragraph whose pieces may be strong, quiet or tapped. They run on from one another,
    /// so give each the spaces it is to have. A line break in a piece breaks the line.
    pub fn rich(self, pieces: impl IntoIterator<Item = Piece<M>>) -> Self {
        self.block(Block::Rich(pieces.into_iter().collect()))
    }
}
