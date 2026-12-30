//! The flexbox style of a node.

use crate::design::{Group, Node, Units};
use taffy::{Dimension, FlexDirection, LengthPercentage, LengthPercentageAuto, Style};

/// The style of `node` within the one that holds it: `across` if that sets its parts side by
/// side, and `grows` if it takes a share of the room left.
pub(super) fn of<M>(node: &Node<M>, units: Units, across: bool, grows: bool) -> Style {
    let px = |u| units.px(u) as f32;
    let mut style = Style::default();
    style.margin.bottom = LengthPercentageAuto::length(px(node.style.below));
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
    style
}

/// Adds how a group sets out what it holds.
pub(super) fn group(style: &mut Style, group: Group, units: Units) {
    let px = |u| units.px(u) as f32;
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
}
