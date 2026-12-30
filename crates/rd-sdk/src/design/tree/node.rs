//! One part of a page, and its name.

use super::Style;
use crate::design::Block;

/// What tells a node from the others of its page, and stays the same when the page is made
/// afresh: its kind, and how many of that kind are before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Id(u64);

impl Id {
    /// The line typed into in a dialog, which is no node.
    pub(crate) const DIALOG: Self = Self(u64::MAX);

    pub(super) fn new(named: u64) -> Self {
        Self(named)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Node<M> {
    pub(crate) id: Id,
    pub(crate) style: Style,
    pub(crate) block: Block<M>,
    /// What a finger resting on it says about it, where nothing else comes of that.
    pub(crate) tip: Option<String>,
    pub(crate) children: Vec<Node<M>>,
}
