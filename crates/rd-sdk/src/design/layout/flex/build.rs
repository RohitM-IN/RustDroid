//! Makes Taffy's tree from a page's.

use super::super::sizes;
use super::kinds::fills;
use super::style;
use crate::design::{Block, Group, Measure, Node, Units};
use taffy::{
    Dimension, Display, FlexDirection, LengthPercentageAuto, NodeId, Position, Style, TaffyResult,
    TaffyTree,
};

/// What the recursion down the tree builds up.
pub(super) struct Build<'a, 'm, M> {
    pub(super) units: Units,
    pub(super) measure: &'m dyn Measure,
    pub(super) inner: u32,
    /// The height of what shows of the page.
    pub(super) room: u32,
    pub(super) taffy: TaffyTree<usize>,
    pub(super) nodes: Vec<&'a Node<M>>,
    pub(super) ids: Vec<NodeId>,
    pub(super) carded: Vec<bool>,
    pub(super) parents: Vec<Option<usize>>,
}

impl<'a, 'm, M> Build<'a, 'm, M> {
    pub(super) fn new(units: Units, measure: &'m dyn Measure, inner: u32, room: u32) -> Self {
        Self {
            units,
            measure,
            inner,
            room,
            taffy: TaffyTree::new(),
            nodes: Vec::new(),
            ids: Vec::new(),
            carded: Vec::new(),
            parents: Vec::new(),
        }
    }

    /// Adds `top` and all under it, one below another, and gives the node that holds them.
    pub(super) fn root(&mut self, top: &'a [Node<M>]) -> NodeId {
        let children: Vec<_> = top
            .iter()
            .map(|node| self.add(node, false, false, None))
            .collect();
        let mut style = Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        };
        style.size.width = Dimension::length(self.inner as f32);
        style.min_size.height = LengthPercentageAuto::length(self.room as f32);
        self.taffy
            .new_with_children(style, &children)
            .expect("the nodes are in the tree")
    }

    fn add(
        &mut self,
        node: &'a Node<M>,
        across: bool,
        carded: bool,
        parent: Option<usize>,
    ) -> NodeId {
        self.parents.push(parent);
        let at = self.nodes.len();
        self.nodes.push(node);
        self.carded.push(carded);
        self.ids.push(NodeId::new(0));

        let grows = fills(node);
        let mut style = style::of(node, self.units, across, grows);
        let id = match node.block {
            Block::Group { kind, .. } => self.group(node, kind, style, at, carded),
            _ => {
                // What fills starts from its least height and grows from there.
                if grows && !across && node.style.weight != Some(0) {
                    let size = sizes::of(node, self.units, self.measure, self.inner);
                    style.flex_basis = Dimension::length(size.height as f32);
                }
                self.taffy.new_leaf_with_context(style, at)
            }
        };
        let id = id.expect("a new node has no parent yet");
        self.ids[at] = id;
        id
    }

    /// A node that holds others, which are added under it.
    fn group(
        &mut self,
        node: &'a Node<M>,
        group: Group,
        mut style: Style,
        at: usize,
        carded: bool,
    ) -> TaffyResult<NodeId> {
        style::group(&mut style, group, node, self.units);
        if matches!(group, Group::Panes { .. }) {
            style.size.height = Dimension::length(self.room as f32);
        }
        if group == Group::Sheet {
            // Over the page, and no taller than what shows of it.
            style.position = Position::Absolute;
            style.inset.top = LengthPercentageAuto::length(0.0);
            style.inset.left = LengthPercentageAuto::length(0.0);
            style.inset.right = LengthPercentageAuto::length(0.0);
            style.max_size.height = LengthPercentageAuto::length(self.room as f32);
        }
        let inside = matches!(group, Group::Card | Group::Sheet) || carded;
        let children: Vec<_> = node
            .children
            .iter()
            .enumerate()
            .map(|(nth, child)| {
                let across = matches!(group, Group::Row | Group::Panes { .. });
                let id = self.add(child, across, inside, Some(at));
                // On a narrow screen one pane is put away.
                if let Group::Panes { open } = group
                    && !self.units.two_panes()
                    && open != (nth == 1)
                {
                    self.hide(id);
                }
                id
            })
            .collect();
        self.taffy.new_with_children(style, &children)
    }

    fn hide(&mut self, id: NodeId) {
        let mut style = self
            .taffy
            .style(id)
            .expect("the node is in the tree")
            .clone();
        style.display = Display::None;
        self.taffy
            .set_style(id, style)
            .expect("the node is in the tree");
    }
}
