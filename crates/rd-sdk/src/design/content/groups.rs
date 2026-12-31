//! Parts that hold other parts.

use crate::Keys;
use crate::design::tree::Style;
use crate::design::{Align, Block, Group, Justify, Page, Tone, item, popup};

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

    /// Parts one below another in a box `height` units tall, which a finger scrolls.
    pub fn scroll(self, height: u32, parts: impl FnOnce(Self) -> Self) -> Self {
        self.group(Group::Scroll(height), parts)
    }

    /// A choice of one of `options`, on a row that shows the `chosen` one. While `open` they
    /// drop down from the row, over the page: for a short list, as it does not scroll. `toggle`
    /// opens or closes, and `pick` is given the place of one chosen.
    pub fn dropdown(
        mut self,
        title: &str,
        options: &[&str],
        chosen: usize,
        open: bool,
        toggle: M,
        pick: impl Fn(usize) -> M,
    ) -> Self
    where
        M: Clone,
    {
        let now = options.get(chosen).copied().unwrap_or_default();
        self = self.item(item(title).value(now).tap(toggle.clone()));
        if !open {
            return self;
        }
        let mut list = popup(toggle).under(title);
        for (at, &option) in options.iter().enumerate() {
            let tone = if at == chosen {
                Tone::Usual
            } else {
                Tone::Quiet
            };
            list = list.choice(option, pick(at), tone);
        }
        self.dialog(Some(list))
    }

    /// A field to search with, and a way to clear it once something is in it.
    pub fn search(self, value: &str, changed: fn(String) -> M) -> Self {
        let words = self.words;
        self.row(|row| {
            let row = row
                .field(value, words.search, changed)
                .keyboard(Keys::Search);
            if value.is_empty() {
                return row;
            }
            row.button(words.clear, changed(String::new()), Tone::Quiet)
                .weight(0)
        })
    }

    /// Whether the part just added can be used now. One that cannot is faded and answers
    /// nothing, as is all that is in a group. A row also has [`crate::design::Item::enabled`].
    pub fn enabled(self, enabled: bool) -> Self {
        self.styled(|style| style.disabled = !enabled)
    }

    /// A list and what was chosen from it: side by side on a wide screen, each scrolling by
    /// itself. On a narrow one `detail` shows alone while `open`, and `list` otherwise, so
    /// give the page a [`Page::back`] while open. It fills the screen under the top bar.
    pub fn panes(
        self,
        open: bool,
        list: impl FnOnce(Self) -> Self,
        detail: impl FnOnce(Self) -> Self,
    ) -> Self {
        self.group(Group::Panes { open }, |page| {
            page.scroll(0, list)
                .margin(0)
                .weight(2)
                .scroll(0, detail)
                .margin(0)
                .weight(3)
        })
    }

    /// A sheet over the bottom of the page, holding what `parts` adds, which scrolls if it
    /// is more than the screen. Back, or a tap outside it, gives `dismiss`. Add it after the
    /// page's parts, and only while it is up.
    pub fn sheet(mut self, dismiss: M, parts: impl FnOnce(Self) -> Self) -> Self {
        self.lowered = Some(dismiss);
        self.group(Group::Sheet, parts)
    }

    /// Says something about the part just added while a finger rests on it, unless it does
    /// something of its own then.
    pub fn tip(mut self, text: impl Into<String>) -> Self {
        if let Some(node) = self.tree.last_mut() {
            node.tip = Some(text.into());
        }
        self
    }

    /// What tapping the group just added does, wherever in it no part answers by itself.
    pub fn tap(mut self, message: M) -> Self {
        if let Some(Block::Group { tap, .. }) = self.tree.last_mut().map(|n| &mut n.block) {
            *tap = Some(message);
        }
        self
    }

    /// What resting a finger on the group just added does.
    pub fn hold(mut self, message: M) -> Self {
        if let Some(Block::Group { hold, .. }) = self.tree.last_mut().map(|n| &mut n.block) {
            *hold = Some(message);
        }
        self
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
    /// page.row(|row| row.field(&self.to, "To", Msg::To).weight(3).button("Go", Msg::Go, Tone::Usual))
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
