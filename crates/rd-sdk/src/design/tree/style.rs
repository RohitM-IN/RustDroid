//! How a node sits among the others.

use crate::design::{Align, Block, Group, Justify};

/// How a node sits among the others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Style {
    /// Room after it, in units.
    pub(crate) below: u32,
    /// Its share of the room along the group that holds it; 0 is only as much as it needs.
    pub(crate) weight: Option<u32>,
    /// The room between the parts of a group, in units.
    pub(crate) between: Option<u32>,
    /// Where the parts of a group sit across it; without it they are stretched across.
    pub(crate) align: Option<Align>,
    /// Where the parts of a group sit along it.
    pub(crate) justify: Justify,
    /// Faded, and nothing in it answers a finger.
    pub(crate) disabled: bool,
}

impl Style {
    pub(super) fn of<M>(block: &Block<M>) -> Self {
        let below = match block {
            Block::Group {
                kind: Group::Card | Group::Scroll(_),
                ..
            } => 8,
            Block::Group { .. } => 0,
            Block::Gap
            | Block::Space(_)
            | Block::Editor { .. }
            | Block::Empty { .. }
            | Block::Viewer(_)
            | Block::List(_)
            | Block::Tiles(_) => 0,
            Block::Item(_) | Block::Stepper { .. } => 2,
            Block::Label(_) => 4,
            Block::Divider => 12,
            Block::Progress(_) => 16,
            Block::Rich(_) => 4,
            Block::Button { .. }
            | Block::Icon { .. }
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
        Self {
            below,
            weight: None,
            between: None,
            align: None,
            justify: Justify::Start,
            disabled: false,
        }
    }
}
