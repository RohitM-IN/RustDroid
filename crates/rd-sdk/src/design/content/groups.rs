//! Parts that hold other parts.

use crate::design::tree::Style;
use crate::design::{Align, Group, Justify, Page};

impl<M> Page<M> {
    fn group(mut self, group: Group, parts: impl FnOnce(Self) -> Self) -> Self {
        let above = self.tree.open();
        let mut page = parts(self);
        page.tree.close(group, above);
        page
    }

    /// Parts side by side, sharing the width: what `parts` adds.
    ///
    /// ```ignore
    /// page.row(|row| row.button("No", Msg::No, Tone::Quiet).button("Yes", Msg::Yes, Tone::Usual))
    /// ```
    pub fn row(self, parts: impl FnOnce(Self) -> Self) -> Self {
        self.group(Group::Row, parts)
    }

    /// Parts one below another, as one part: to put several in a place of a [`Page::row`].
    pub fn column(self, parts: impl FnOnce(Self) -> Self) -> Self {
        self.group(Group::Column, parts)
    }

    /// Parts that belong together, on a card.
    pub fn card(self, parts: impl FnOnce(Self) -> Self) -> Self {
        self.group(Group::Card, parts)
    }
}

/// How the part just added sits. After a [`Page::row`], [`Page::column`] or [`Page::card`], that
/// is the group as a whole. Sizes are in units.
impl<M> Page<M> {
    fn styled(mut self, set: impl FnOnce(&mut Style)) -> Self {
        if let Some(node) = self.tree.last_mut() {
            set(&mut node.style);
        }
        self
    }

    /// The part's share of the room along what holds it: of the width in a row, where each part
    /// has 1 unless said, and of the height left over otherwise. With 0 it is only as large as
    /// what is in it.
    ///
    /// ```ignore
    /// page.row(|row| row.input(&self.to, "To", Msg::To).weight(3).button("Go", Msg::Go, Tone::Usual))
    /// ```
    pub fn weight(self, weight: u32) -> Self {
        self.styled(|style| style.weight = Some(weight))
    }

    /// The room after the part.
    pub fn margin(self, units: u32) -> Self {
        self.styled(|style| style.below = units)
    }

    /// The room between the parts of a group.
    pub fn spacing(self, units: u32) -> Self {
        self.styled(|style| style.between = Some(units))
    }

    /// Where the parts of a group sit across it: up and down in a row, side to side otherwise.
    /// Each is then only as large that way as what is in it.
    pub fn align(self, align: Align) -> Self {
        self.styled(|style| style.align = Some(align))
    }

    /// Where the parts of a group sit along it, when none takes the room left: in a row, parts
    /// of [`Page::weight`] 0.
    pub fn justify(self, justify: Justify) -> Self {
        self.styled(|style| style.justify = justify)
    }
}
