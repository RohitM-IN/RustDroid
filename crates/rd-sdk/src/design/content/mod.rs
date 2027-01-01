//! What goes on a page.

use crate::design::parts::{Drawing, Gesture, Image, Viewer};
use crate::design::{Align, Block, Height, Label, Page, TextStyle, Tone};

mod collections;
mod controls;
mod dial;
mod figures;
mod groups;
mod pickers;
mod rich;

pub use figures::Figures;
pub use rich::Piece;

impl<M> Page<M> {
    fn block(mut self, block: Block<M>) -> Self {
        self.tree.push(block);
        self
    }

    fn words(self, text: String, style: TextStyle, muted: bool, step: Option<u32>) -> Self {
        let inset = if style == TextStyle::Body { 4 } else { 0 };
        self.block(Block::Label(Label {
            text,
            style,
            muted,
            step,
            inset,
        }))
    }

    pub fn header(self, text: impl Into<String>) -> Self {
        self.words(text.into(), TextStyle::Caption, true, None)
    }

    /// Text in a style of the application's choosing, on as many lines as it needs.
    pub fn label(self, text: impl Into<String>, style: TextStyle) -> Self {
        let step = match style {
            TextStyle::Caption => 20,
            TextStyle::Display => 88,
            TextStyle::Figure => 64,
            TextStyle::Title | TextStyle::Result => 40,
            _ => 24,
        };
        self.words(text.into(), style, false, Some(step))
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
        let mut parts = parts.into_iter().peekable();
        self.row(|mut row| {
            while let Some((name, message)) = parts.next() {
                // The last is here already, and leads nowhere.
                row = if parts.peek().is_some() {
                    row.button(name, message, Tone::Quiet)
                } else {
                    row.label(name, TextStyle::Action)
                }
                // As wide as its name, not a share of the row.
                .weight(0);
            }
            row
        })
        .spacing(4)
        .align(Align::Middle)
    }

    /// A paragraph, on as many lines as it needs.
    pub fn text(self, text: impl Into<String>) -> Self {
        self.words(text.into(), TextStyle::Body, false, Some(24))
    }

    /// A quiet line. Nothing is added for an empty one.
    pub fn note(self, text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() {
            return self;
        }
        self.words(text, TextStyle::Caption, true, Some(20))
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
