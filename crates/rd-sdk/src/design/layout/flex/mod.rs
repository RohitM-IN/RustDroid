//! Where the nodes of a page's tree go: flexbox, by Taffy.

use super::sizes::{self, Size};
use crate::Rect;
use crate::design::{Block, Group, Measure, Node, Units};
use taffy::{
    AvailableSpace, Dimension, Display, FlexDirection, LengthPercentageAuto, NodeId, Position,
    Style, TaffyTree, compute_leaf_layout,
};

mod style;

/// The nodes of a tree and where each is, in the order of the tree from the top.
pub(super) struct Placed<'a, M> {
    pub(super) nodes: Vec<&'a Node<M>>,
    /// Across the screen, and down from the top of what scrolls.
    pub(super) rects: Vec<Rect>,
    /// Which are on a card.
    pub(super) carded: Vec<bool>,
    /// The place of the node holding each.
    pub(super) parents: Vec<Option<usize>>,
    pub(super) words: Vec<Vec<String>>,
    pub(super) chips: Vec<Vec<Rect>>,
    pub(super) pieces: Vec<Vec<usize>>,
    /// Where the last of them ends, with the room after it.
    pub(super) end: u32,
}

/// What the recursion down the tree builds up.
struct Build<'a, 'm, M> {
    units: Units,
    measure: &'m dyn Measure,
    inner: u32,
    /// The height of what shows of the page.
    room: u32,
    taffy: TaffyTree<usize>,
    nodes: Vec<&'a Node<M>>,
    ids: Vec<NodeId>,
    carded: Vec<bool>,
    parents: Vec<Option<usize>>,
}

/// Whether it, or anything in it, takes a share of the room left.
fn fills<M>(node: &Node<M>) -> bool {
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
pub(super) fn panes<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Panes { .. },
            ..
        }
    )
}

/// Whether it is a sheet over the page.
pub(super) fn sheet<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Sheet,
            ..
        }
    )
}

/// Whether it is a box that a finger scrolls.
pub(super) fn scrolls<M>(node: &Node<M>) -> bool {
    matches!(
        node.block,
        Block::Group {
            kind: Group::Scroll(_) | Group::Sheet,
            ..
        }
    )
}

impl<'a, M> Build<'a, '_, M> {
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
            Block::Group { kind: group, .. } => {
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
        room,
        taffy: TaffyTree::new(),
        nodes: Vec::new(),
        ids: Vec::new(),
        carded: Vec::new(),
        parents: Vec::new(),
    };
    let children: Vec<_> = top
        .iter()
        .map(|node| build.add(node, false, false, None))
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
        parents,
        ..
    } = build;
    let root = taffy
        .new_with_children(style, &children)
        .expect("the nodes are in the tree");

    let space = taffy::Size {
        width: AvailableSpace::Definite(inner as f32),
        height: AvailableSpace::MaxContent,
    };
    // What was last worked out for each node and at what width, so that text is not broken into
    // lines again for a width it has been broken for.
    let mut sized: Vec<Option<(u32, Size)>> = nodes.iter().map(|_| None).collect();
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
                    // Not stretched, it is as wide as what is in it, within what there is.
                    let width = known.width.unwrap_or_else(|| {
                        let most = match available.width {
                            AvailableSpace::Definite(width) => width,
                            _ => inner as f32,
                        };
                        let own = sizes::natural(&nodes[at].block, units, measure);
                        own.map_or(most, |own| (own as f32).min(most))
                    });
                    let height = known.height.unwrap_or_else(|| {
                        let width = width as u32;
                        let size = match &mut sized[at] {
                            Some((for_width, size)) if *for_width == width => size,
                            slot => {
                                let size = sizes::of(nodes[at], units, measure, width);
                                &mut slot.insert((width, size)).1
                            }
                        };
                        size.height as f32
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
    let mut pieces = Vec::with_capacity(count);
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
        // What is in a box that scrolls does not make the page longer.
        let mut holders = std::iter::successors(parents[at], |&p| parents[p]);
        if !sheet(node) && !holders.any(|p| scrolls(nodes[p])) {
            end = end.max(rect.y + rect.height + units.px(node.style.below));
        }
        let Size {
            words: said,
            chips: places,
            pieces: of,
            ..
        } = match sized[at].take() {
            Some((width, size)) if width == rect.width => size,
            _ => sizes::of(node, units, measure, rect.width),
        };
        rects.push(rect);
        words.push(said);
        chips.push(places);
        pieces.push(of);
    }

    // A sheet, with all in it, comes down to the bottom of what shows.
    if let Some(at) = nodes.iter().position(|node| sheet(node)) {
        let down = (room + units.px(12)).saturating_sub(rects[at].height);
        let mut in_it = vec![false; count];
        for i in at..count {
            in_it[i] = i == at || parents[i].is_some_and(|p| in_it[p]);
            if in_it[i] {
                rects[i].y += down;
            }
        }
    }

    Placed {
        nodes,
        rects,
        carded,
        parents,
        words,
        chips,
        pieces,
        end,
    }
}
