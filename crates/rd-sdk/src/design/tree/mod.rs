//! The tree a page is made of. A node is shown above its children.

use crate::design::{Block, Group};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::{Discriminant, discriminant};

mod node;
mod style;
#[cfg(test)]
mod tests;

pub(crate) use node::{Id, Node};
pub(crate) use style::Style;

/// The nodes at the top of a page, each with what is under it.
#[derive(Debug, Clone)]
pub(crate) struct Tree<M> {
    nodes: Vec<Node<M>>,
    /// How many of each kind there are, to name the next.
    counts: HashMap<Discriminant<Block<M>>, u32>,
}

impl<M> Tree<M> {
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            counts: HashMap::new(),
        }
    }

    fn node(&mut self, block: Block<M>) -> Node<M> {
        let kind = discriminant(&block);
        let nth = self.counts.entry(kind).or_default();
        let mut hasher = DefaultHasher::new();
        (kind, *nth).hash(&mut hasher);
        *nth += 1;
        Node {
            id: Id::new(hasher.finish()),
            style: Style::of(&block),
            block,
            children: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, block: Block<M>) {
        let node = self.node(block);
        self.nodes.push(node);
    }

    /// Starts a group: what is added until [`Tree::close`] goes in it. Gives what was there.
    pub(crate) fn open(&mut self) -> Vec<Node<M>> {
        std::mem::take(&mut self.nodes)
    }

    /// Ends a group, putting it after what [`Tree::open`] gave.
    pub(crate) fn close(&mut self, group: Group, above: Vec<Node<M>>) {
        let children = std::mem::replace(&mut self.nodes, above);
        let mut node = self.node(Block::Group(group));
        node.children = children;
        self.nodes.push(node);
    }

    /// The nodes at the top.
    pub(crate) fn top(&self) -> &[Node<M>] {
        &self.nodes
    }

    /// Every node, from the top of the page down.
    pub(crate) fn walk(&self) -> impl Iterator<Item = &Node<M>> {
        let mut left: Vec<&Node<M>> = self.nodes.iter().rev().collect();
        std::iter::from_fn(move || {
            let next = left.pop()?;
            left.extend(next.children.iter().rev());
            Some(next)
        })
    }

    /// The node at a place in [`Tree::walk`].
    pub(crate) fn get(&self, at: usize) -> Option<&Node<M>> {
        self.walk().nth(at)
    }

    /// The place in [`Tree::walk`] of a node.
    pub(crate) fn position(&self, id: Id) -> Option<usize> {
        self.walk().position(|node| node.id == id)
    }

    /// The node just added: the last of [`Tree::walk`].
    pub(crate) fn last_mut(&mut self) -> Option<&mut Node<M>> {
        let mut last = self.nodes.last_mut()?;
        while !last.children.is_empty() {
            last = last.children.last_mut()?;
        }
        Some(last)
    }
}
