//! How a node sits among the others.

use crate::design::{Block, Group};

/// How a node sits among the others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Style {
    /// Room after it, in units.
    pub(crate) below: u32,
}

impl Style {
    pub(super) fn of<M>(block: &Block<M>) -> Self {
        let below = match block {
            Block::Group(Group::Card) => 8,
            Block::Group(Group::Row | Group::Column) => 0,
            Block::Gap
            | Block::Space(_)
            | Block::Editor { .. }
            | Block::Empty { .. }
            | Block::Viewer(_)
            | Block::List(_)
            | Block::Tiles(_) => 0,
            Block::Item(_) | Block::Stepper { .. } => 2,
            Block::Header(_) | Block::Note(_) | Block::Text(_) => 4,
            Block::Divider => 12,
            Block::Progress(_) => 16,
            Block::Button { .. }
            | Block::Input { .. }
            | Block::Chips(_)
            | Block::Spinner
            | Block::Figures { .. }
            | Block::Grid(_)
            | Block::Drawing(_)
            | Block::Slider { .. }
            | Block::Segmented { .. }
            | Block::Picture { .. }
            | Block::Crumbs(_) => 8,
        };
        Self { below }
    }
}
