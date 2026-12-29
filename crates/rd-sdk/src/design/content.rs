//! What goes on a page, one below another.

use super::{Block, Item, Page, Tone};
use crate::Typed;

impl<M> Page<M> {
    pub fn header(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Header(text.into()));
        self
    }

    /// Room between groups that have no header.
    pub fn gap(mut self) -> Self {
        self.blocks.push(Block::Gap);
        self
    }

    pub fn item(mut self, item: Item<M>) -> Self {
        self.blocks.push(Block::Item(item));
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.blocks.extend(items.into_iter().map(Block::Item));
        self
    }

    /// Items under a header.
    pub fn section(self, header: &str, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.header(header).items(items)
    }

    pub fn button(mut self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.blocks.push(Block::Button {
            label: label.into(),
            message,
            tone,
        });
        self
    }

    /// One line to type into. `typed` makes the message for each key.
    pub fn input(mut self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.blocks.push(Block::Input {
            value: value.into(),
            hint: hint.into(),
            typed,
        });
        self
    }

    /// Lines to type into, filling what is left of the screen. The keyboard comes up with it.
    pub fn editor(mut self, value: &str, typed: fn(Typed) -> M) -> Self {
        self.blocks.push(Block::Editor {
            value: value.into(),
            typed,
        });
        self
    }

    /// A paragraph, on as many lines as it needs.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Text(text.into()));
        self
    }

    /// A quiet line. Nothing is added for an empty one.
    pub fn note(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if !text.is_empty() {
            self.blocks.push(Block::Note(text));
        }
        self
    }

    pub fn progress(mut self, done: u32) -> Self {
        self.blocks.push(Block::Progress(done));
        self
    }

    pub fn empty(mut self, title: &str, hint: &str) -> Self {
        self.blocks.push(Block::Empty {
            title: title.into(),
            hint: hint.into(),
        });
        self
    }
}
