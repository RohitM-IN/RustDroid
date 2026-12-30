//! Where the nodes of a page's tree go: flexbox, by Taffy.

use super::sizes::{self, Size};
use crate::Rect;
use crate::design::{Block, Group, Measure, Node, Units};
use taffy::{
    AvailableSpace, Dimension, FlexDirection, LengthPercentage, LengthPercentageAuto, NodeId,
    Style, TaffyTree, compute_leaf_layout,
};

/// The nodes of a tree and where each is, in the order of the tree from the top.
pub(super) struct Placed<'a, M> {
    pub(super) nodes: Vec<&'a Node<M>>,
    /// Across the screen, and down from the top of what scrolls.
    pub(super) rects: Vec<Rect>,
    /// Which are on a card.
    pub(super) carded: Vec<bool>,
    pub(super) words: Vec<Vec<String>>,
    pub(super) chips: Vec<Vec<Rect>>,
    /// Where the last of them ends, with the room after it.
    pub(super) end: u32,
}

/// What the recursion down the tree builds up.
struct Build<'a, 'm, M> {
    units: Units,
    measure: &'m dyn Measure,
    inner: u32,
    taffy: TaffyTree<usize>,
    nodes: Vec<&'a Node<M>>,
    ids: Vec<NodeId>,
    carded: Vec<bool>,
}

/// Whether it, or anything in it, takes a share of the room left.
fn fills<M>(node: &Node<M>, units: Units, measure: &dyn Measure, inner: u32) -> bool {
    match node.block {
        Block::Group(_) => node
            .children
            .iter()
            .any(|child| fills(child, units, measure, inner)),
        _ => sizes::of(node, units, measure, inner).fills,
    }
}

impl<'a, M> Build<'a, '_, M> {
    fn add(&mut self, node: &'a Node<M>, across: bool, carded: bool) -> NodeId {
        let px = |u| self.units.px(u) as f32;
        let at = self.nodes.len();
        self.nodes.push(node);
        self.carded.push(carded);
        self.ids.push(NodeId::new(0));

        let mut style = Style::default();
        style.margin.bottom = LengthPercentageAuto::length(px(node.style.below));
        let grows = fills(node, self.units, self.measure, self.inner);
        if across {
            // Side by side, each takes as much of the width as the others.
            style.flex_grow = 1.0;
            style.flex_basis = Dimension::length(0.0);
            style.min_size.width = LengthPercentageAuto::length(0.0);
        } else {
            style.flex_shrink = 0.0;
            if grows {
                style.flex_grow = 1.0;
            }
        }

        let id = match node.block {
            Block::Group(group) => {
                style.flex_direction = match group {
                    Group::Row => FlexDirection::Row,
                    Group::Column | Group::Card => FlexDirection::Column,
                };
                if group == Group::Row {
                    style.gap.width = LengthPercentage::length(px(8));
                }
                if group == Group::Card {
                    let edge = LengthPercentage::length(px(8));
                    style.padding.left = edge;
                    style.padding.right = edge;
                    style.padding.top = edge;
                    style.padding.bottom = edge;
                }
                let inside = group == Group::Card || carded;
                let children: Vec<_> = node
                    .children
                    .iter()
                    .map(|child| self.add(child, group == Group::Row, inside))
                    .collect();
                self.taffy.new_with_children(style, &children)
            }
            _ => {
                // What fills starts from its least height and grows from there.
                if grows && !across {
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
}

/// Lays out `top`, `inner` pixels wide, from `left`. What fills shares what is left of `room`.
pub(super) fn place<'a, M>(
    top: &'a [Node<M>],
    units: Units,
    measure: &dyn Measure,
    left: u32,
    inner: u32,
    room: u32,
) -> Placed<'a, M> {
    let mut build = Build {
        units,
        measure,
        inner,
        taffy: TaffyTree::new(),
        nodes: Vec::new(),
        ids: Vec::new(),
        carded: Vec::new(),
    };
    let children: Vec<_> = top
        .iter()
        .map(|node| build.add(node, false, false))
        .collect();
    let mut style = Style {
        flex_direction: FlexDirection::Column,
        ..Style::default()
    };
    style.size.width = Dimension::length(inner as f32);
    style.min_size.height = LengthPercentageAuto::length(room as f32);
    let Build {
        mut taffy,
        nodes,
        ids,
        carded,
        ..
    } = build;
    let root = taffy
        .new_with_children(style, &children)
        .expect("the nodes are in the tree");

    let space = taffy::Size {
        width: AvailableSpace::Definite(inner as f32),
        height: AvailableSpace::MaxContent,
    };
    taffy
        .compute_layout_with_measure(root, space, |inputs, _, context, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    let Some(&mut at) = context else {
                        return taffy::Size::ZERO;
                    };
                    let width = known.width.unwrap_or(match available.width {
                        AvailableSpace::Definite(width) => width,
                        _ => inner as f32,
                    });
                    let height = known.height.unwrap_or_else(|| {
                        sizes::of(nodes[at], units, measure, width as u32).height as f32
                    });
                    taffy::Size { width, height }
                },
            )
        })
        .expect("the root is in the tree");

    let count = nodes.len();
    let mut rects = Vec::with_capacity(count);
    let mut words = Vec::with_capacity(count);
    let mut chips = Vec::with_capacity(count);
    let mut end = 0;
    for (at, node) in nodes.iter().enumerate() {
        let layout = taffy.layout(ids[at]).expect("the node is in the tree");
        let (mut x, mut y) = (layout.location.x, layout.location.y);
        // Taffy says where a node is within the one that holds it.
        let mut above = taffy.parent(ids[at]);
        while let Some(parent) = above.filter(|&parent| parent != root) {
            let holder = taffy.layout(parent).expect("the node is in the tree");
            x += holder.location.x;
            y += holder.location.y;
            above = taffy.parent(parent);
        }
        let rect = Rect::new(
            left + x as u32,
            y as u32,
            layout.size.width as u32,
            layout.size.height as u32,
        );
        end = end.max(rect.y + rect.height + units.px(node.style.below));
        let Size {
            words: said,
            chips: places,
            ..
        } = sizes::of(node, units, measure, rect.width);
        rects.push(rect);
        words.push(said);
        chips.push(places);
    }

    Placed {
        nodes,
        rects,
        carded,
        words,
        chips,
        end,
    }
}
