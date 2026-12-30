//! The flexbox style of a node.

use crate::design::{Align, Group, Justify, Node, Units};
use taffy::{
    AlignItems, Dimension, FlexDirection, JustifyContent, LengthPercentage, LengthPercentageAuto,
    Overflow, Style,
};

/// The style of `node` within the one that holds it: `across` if that sets its parts side by
/// side, and `grows` if it takes a share of the room left.
pub(super) fn of<M>(node: &Node<M>, units: Units, across: bool, grows: bool) -> Style {
    let px = |u| units.px(u) as f32;
    let mut style = Style::default();
    style.margin.bottom = LengthPercentageAuto::length(px(node.style.below));
    if across {
        style.min_size.width = LengthPercentageAuto::length(0.0);
        // Side by side, each takes an equal share of the width unless it says otherwise. One of
        // no weight starts as wide as what is in it, and gives way if there is not the room.
        let weight = node.style.weight.unwrap_or(1);
        if weight > 0 {
            style.flex_grow = weight as f32;
            style.flex_basis = Dimension::length(0.0);
        }
    } else {
        style.flex_shrink = 0.0;
        let weight = node.style.weight.unwrap_or(u32::from(grows));
        style.flex_grow = weight as f32;
    }
    style
}

/// Adds how a group sets out what it holds.
pub(super) fn group<M>(style: &mut Style, group: Group, node: &Node<M>, units: Units) {
    let px = |u| units.px(u) as f32;
    let asked = &node.style;
    style.flex_direction = match group {
        Group::Row | Group::Panes { .. } => FlexDirection::Row,
        Group::Column | Group::Card | Group::Scroll(_) | Group::Sheet => FlexDirection::Column,
    };
    if let Group::Scroll(height) = group {
        // With no height of its own it is stretched to what holds it.
        if height > 0 {
            style.size.height = Dimension::length(px(height));
        }
        style.overflow.y = Overflow::Scroll;
    }
    if let Group::Panes { .. } = group {
        style.gap.width = LengthPercentage::length(px(asked.between.unwrap_or(12)));
    } else if group == Group::Row {
        style.gap.width = LengthPercentage::length(px(asked.between.unwrap_or(8)));
    } else {
        style.gap.height = LengthPercentage::length(px(asked.between.unwrap_or(0)));
    }
    if let Some(align) = asked.align {
        style.align_items = match align {
            Align::Start => AlignItems::FLEX_START,
            Align::Middle => AlignItems::CENTER,
            Align::End => AlignItems::FLEX_END,
        };
    }
    style.justify_content = match asked.justify {
        Justify::Start => JustifyContent::FLEX_START,
        Justify::Middle => JustifyContent::CENTER,
        Justify::End => JustifyContent::FLEX_END,
        Justify::Between => JustifyContent::SPACE_BETWEEN,
    };
    if group == Group::Sheet {
        style.overflow.y = Overflow::Scroll;
    }
    if matches!(group, Group::Card | Group::Sheet) {
        let edge = LengthPercentage::length(px(8));
        style.padding.left = edge;
        style.padding.right = edge;
        style.padding.top = edge;
        style.padding.bottom = edge;
    }
}
