//! Has Taffy work out the tree, measuring what is in the nodes that hold no others.

use super::super::sizes::{self, Size};
use crate::design::{Measure, Node, Units};
use taffy::{AvailableSpace, NodeId, TaffyTree, compute_leaf_layout};

/// What was last worked out for each node and at what width, so that text is not broken into
/// lines again for a width it has been broken for.
pub(super) type Sized = Vec<Option<(u32, Size)>>;

pub(super) fn solve<M>(
    taffy: &mut TaffyTree<usize>,
    root: NodeId,
    nodes: &[&Node<M>],
    units: Units,
    measure: &dyn Measure,
    inner: u32,
) -> Sized {
    let space = taffy::Size {
        width: AvailableSpace::Definite(inner as f32),
        height: AvailableSpace::MaxContent,
    };
    let mut sized: Sized = nodes.iter().map(|_| None).collect();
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
    sized
}
