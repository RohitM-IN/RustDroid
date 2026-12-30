//! Large lines of figures, as a clock's.

use crate::design::block::Figure;
use crate::design::{Align, Block, Height, Page, TextStyle};

/// Large lines of figures. See [`Page::figures`].
pub struct Figures<M> {
    lines: Vec<Figure>,
    align: Align,
    card: bool,
    height: Height,
    hold: Option<M>,
}

impl<M> Default for Figures<M> {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            align: Align::Middle,
            card: false,
            height: Height::Units(120),
            hold: None,
        }
    }
}

impl<M> Figures<M> {
    pub fn line(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        let text = text.into();
        self.lines.push(Figure {
            text,
            style,
            muted: false,
        });
        self
    }

    /// A quieter [`Figures::line`].
    pub fn muted(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        let text = text.into();
        self.lines.push(Figure {
            text,
            style,
            muted: true,
        });
        self
    }

    /// Against the right edge rather than in the middle.
    pub fn at_end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    pub fn card(mut self) -> Self {
        self.card = true;
        self
    }

    pub fn height(mut self, height: Height) -> Self {
        self.height = height;
        self
    }

    /// What resting a finger on them does.
    pub fn hold(mut self, message: M) -> Self {
        self.hold = Some(message);
        self
    }
}

impl<M> Page<M> {
    pub fn figures(self, figures: Figures<M>) -> Self {
        let Figures {
            lines,
            align,
            card,
            height,
            hold,
        } = figures;
        self.block(Block::Figures {
            lines,
            align,
            card,
            height,
            hold,
        })
    }
}
