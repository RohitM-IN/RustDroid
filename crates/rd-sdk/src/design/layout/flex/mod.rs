//! Where the nodes of a page's tree go: flexbox, by Taffy.

mod build;
mod kinds;
mod solve;
mod style;

use self::build::Build;
use self::solve::{Sized, solve};
use super::sizes::{self, Size};
use crate::Rect;
use crate::design::{Measure, Node, Units};
use taffy::NodeId;

pub(super) use self::kinds::{panes, scrolls, sheet};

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

/// Lays out `top`, `inner` pixels wide, from `left`. What fills shares what is left of `room`.
pub(super) fn place<'a, M>(
    top: &'a [Node<M>],
    units: Units,
    measure: &dyn Measure,
    left: u32,
    inner: u32,
    room: u32,
) -> Placed<'a, M> {
    let mut build = Build::new(units, measure, inner, room);
    let root = build.root(top);
    let mut sized = solve(&mut build.taffy, root, &build.nodes, units, measure, inner);
    let mut placed = read_back(build, root, &mut sized, left);
    drop_sheet(&mut placed, room + units.px(12));
    placed
}

/// Where Taffy put each node, on the screen, and what is in it at the width it got.
fn read_back<'a, M>(
    build: Build<'a, '_, M>,
    root: NodeId,
    sized: &mut Sized,
    left: u32,
) -> Placed<'a, M> {
    let Build {
        units,
        measure,
        taffy,
        nodes,
        ids,
        carded,
        parents,
        ..
    } = build;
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

/// A sheet, with all in it, comes down to `bottom`, the bottom of what shows.
fn drop_sheet<M>(placed: &mut Placed<'_, M>, bottom: u32) {
    let Placed {
        nodes,
        rects,
        parents,
        ..
    } = placed;
    if let Some(at) = nodes.iter().position(|node| sheet(node)) {
        let down = bottom.saturating_sub(rects[at].height);
        let mut in_it = vec![false; nodes.len()];
        for i in at..nodes.len() {
            in_it[i] = i == at || parents[i].is_some_and(|p| in_it[p]);
            if in_it[i] {
                rects[i].y += down;
            }
        }
    }
}
