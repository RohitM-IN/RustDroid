//! What goes on a page.

use crate::design::parts::{Drawing, Gesture, Image, Viewer};
use crate::design::{Block, Height, Page};

mod collections;
mod controls;
mod figures;
mod groups;

pub use figures::Figures;

impl<M> Page<M> {
    fn block(mut self, block: Block<M>) -> Self {
        self.tree.push(block);
        self
    }

    pub fn header(self, text: impl Into<String>) -> Self {
        self.block(Block::Header(text.into()))
    }

    /// Room between groups that have no header.
    pub fn gap(self) -> Self {
        self.block(Block::Gap)
    }

    /// Room left empty.
    pub fn space(self, height: Height) -> Self {
        self.block(Block::Space(height))
    }

    /// What the application draws itself.
    pub fn drawing(self, drawing: Drawing<M>) -> Self {
        self.block(Block::Drawing(drawing))
    }

    /// A line across the page.
    pub fn divider(self) -> Self {
        self.block(Block::Divider)
    }

    /// A picture across the page, `height` units tall.
    pub fn picture(self, picture: Image, height: u32, tap: Option<M>) -> Self {
        self.block(Block::Picture {
            picture,
            height,
            tap,
        })
    }

    /// One picture filling what is left, to zoom and move about. The application keeps how far.
    pub fn viewer(
        self,
        picture: Option<Image>,
        zoom: u32,
        moved: (i32, i32),
        gesture: fn(Gesture) -> M,
    ) -> Self {
        self.block(Block::Viewer(Viewer {
            picture,
            zoom,
            moved,
            gesture,
        }))
    }

    /// The way to where this is, each part but the last leading back to it.
    pub fn crumbs(self, parts: impl IntoIterator<Item = (String, M)>) -> Self {
        self.block(Block::Crumbs(parts.into_iter().collect()))
    }

    /// A paragraph, on as many lines as it needs.
    pub fn text(self, text: impl Into<String>) -> Self {
        self.block(Block::Text(text.into()))
    }

    /// A quiet line. Nothing is added for an empty one.
    pub fn note(self, text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() {
            return self;
        }
        self.block(Block::Note(text))
    }

    pub fn progress(self, done: u32) -> Self {
        self.block(Block::Progress(done))
    }

    /// Something is being waited for, and how long it will be is not known. Where it is, use
    /// [`Page::progress`].
    pub fn spinner(self) -> Self {
        self.block(Block::Spinner)
    }

    pub fn empty(self, title: &str, hint: &str) -> Self {
        self.block(Block::Empty {
            title: title.into(),
            hint: hint.into(),
        })
    }
}
