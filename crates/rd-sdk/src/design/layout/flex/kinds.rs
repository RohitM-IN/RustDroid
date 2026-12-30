//! What sort of node one is, as it matters to where it goes.

use super::super::sizes;
use crate::design::{Block, Group, Node};

/// Whether it, or anything in it, takes a share of the room left.
pub(super) fn fills<M>(node: &Node<M>) -> bool {
    match node.block {
        // A box that scrolls is as tall as it says, whatever is in it.
        Block::Group {
            kind: Group::Scroll(_),
            ..
        } => false,
        // It lies over the page.
        Block::Group {
            kind: Group::Sheet, ..
        } => false,
        // Its height is given.
        Block::Group {
            kind: Group::Panes { .. },
            ..
        } => false,
        Block::Group { .. } => node.children.iter().any(fills),
        _ => sizes::fills(&node.block),
    }
}

/// Whether it is two panes.
pub(in super::super) fn panes<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Panes { .. },
            ..
        }
    )
}

/// Whether it is a sheet over the page.
pub(in super::super) fn sheet<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Sheet,
            ..
        }
    )
}

/// Whether it is a box that a finger scrolls.
pub(in super::super) fn scrolls<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Scroll(_) | Group::Sheet,
            ..
        }
    )
}
