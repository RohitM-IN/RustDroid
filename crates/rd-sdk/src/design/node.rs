//! The tree a page is made of. A node is shown above its children.

use super::{Block, Group};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::{Discriminant, discriminant};

/// What tells a node from the others of its page, and stays the same when the page is made
/// afresh: its kind, and how many of that kind are before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Id(u64);

/// How a node sits among the others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Style {
    /// Room after it, in units.
    pub(crate) below: u32,
}

impl Style {
    fn of<M>(block: &Block<M>) -> Self {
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

#[derive(Debug, Clone)]
pub(crate) struct Node<M> {
    pub(crate) id: Id,
    pub(crate) style: Style,
    pub(crate) block: Block<M>,
    pub(crate) children: Vec<Node<M>>,
}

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
            id: Id(hasher.finish()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_each_node_before_its_children() {
        let mut tree = Tree::<()>::new();
        let above = tree.open();
        tree.push(Block::Text("a".into()));
        tree.push(Block::Text("b".into()));
        tree.close(Group::Row, above);
        tree.push(Block::Text("c".into()));
        let said: Vec<_> = tree
            .walk()
            .map(|node| match &node.block {
                Block::Header(text) | Block::Text(text) => text.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(said, ["", "a", "b", "c"]);
    }

    #[test]
    fn a_node_keeps_its_name_when_another_kind_comes_in_above() {
        let mut before = Tree::<()>::new();
        before.push(Block::Text("kept".into()));
        let mut after = Tree::<()>::new();
        after.push(Block::Spinner);
        after.push(Block::Text("kept".into()));
        let id = before.get(0).map(|node| node.id);
        assert_eq!(id, after.get(1).map(|node| node.id));
    }
}
