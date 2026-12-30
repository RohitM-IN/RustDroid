//! Parts that hold other parts.

use crate::design::{Group, Page};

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
