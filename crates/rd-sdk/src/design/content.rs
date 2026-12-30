//! What goes on a page, one below another.

use super::block::{Chip, Figure};
use super::parts::{Cell, Drawing, Gesture, Grid, Image, Rows, Tile, Tiles, Viewer};
use super::steps::{self, Date};
use super::{Align, Block, Group, Height, Item, Page, TextStyle, Tone};
use crate::Typed;
use std::rc::Rc;

/// Large lines of figures. See [`Page::figures`].
pub struct Figures<M> {
    lines: Vec<Figure>,
    align: Align,
    card: bool,
    height: Height,
    hold: Option<M>,
}

impl<M> Default for Figures<M> {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            align: Align::Middle,
            card: false,
            height: Height::Units(120),
            hold: None,
        }
    }
}

impl<M> Figures<M> {
    pub fn line(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        let text = text.into();
        self.lines.push(Figure {
            text,
            style,
            muted: false,
        });
        self
    }

    /// A quieter [`Figures::line`].
    pub fn muted(mut self, text: impl Into<String>, style: TextStyle) -> Self {
        let text = text.into();
        self.lines.push(Figure {
            text,
            style,
            muted: true,
        });
        self
    }

    /// Against the right edge rather than in the middle.
    pub fn at_end(mut self) -> Self {
        self.align = Align::End;
        self
    }

    pub fn card(mut self) -> Self {
        self.card = true;
        self
    }

    pub fn height(mut self, height: Height) -> Self {
        self.height = height;
        self
    }

    /// What resting a finger on them does.
    pub fn hold(mut self, message: M) -> Self {
        self.hold = Some(message);
        self
    }
}

impl<M> Page<M> {
    fn block(mut self, block: Block<M>) -> Self {
        self.tree.push(block);
        self
    }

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

    pub fn header(self, text: impl Into<String>) -> Self {
        self.block(Block::Header(text.into()))
    }

    /// Room between groups that have no header.
    pub fn gap(self) -> Self {
        self.block(Block::Gap)
    }

    /// Room left empty.
    pub fn space(self, height: Height) -> Self {
        self.block(Block::Space(height))
    }

    pub fn item(self, item: Item<M>) -> Self {
        self.block(Block::Item(item))
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Item<M>>) -> Self {
        for item in items {
            self.tree.push(Block::Item(item));
        }
        self
    }

    /// Items under a header.
    pub fn section(self, header: &str, items: impl IntoIterator<Item = Item<M>>) -> Self {
        self.header(header).items(items)
    }

    /// A long list: `make` is asked only for the rows on screen. `detailed` rows have a second
    /// line.
    pub fn list(
        self,
        count: usize,
        detailed: bool,
        make: impl Fn(usize) -> Item<M> + 'static,
    ) -> Self {
        self.block(Block::List(Rows {
            count,
            detailed,
            make: Rc::new(make),
        }))
    }

    /// A grid of pictures, `columns` across: `make` is asked only for those on screen.
    pub fn tiles(
        self,
        count: usize,
        columns: u32,
        make: impl Fn(usize) -> Tile<M> + 'static,
    ) -> Self {
        self.block(Block::Tiles(Tiles {
            count,
            columns: columns.max(1),
            make: Rc::new(make),
        }))
    }

    /// Buttons in rows of `columns`.
    pub fn grid(self, columns: u32, height: Height, cells: Vec<Cell<M>>) -> Self {
        self.block(Block::Grid(Grid {
            columns: columns.max(1),
            cells,
            height,
        }))
    }

    pub fn figures(self, figures: Figures<M>) -> Self {
        let Figures {
            lines,
            align,
            card,
            height,
            hold,
        } = figures;
        self.block(Block::Figures {
            lines,
            align,
            card,
            height,
            hold,
        })
    }

    /// What the application draws itself.
    pub fn drawing(self, drawing: Drawing<M>) -> Self {
        self.block(Block::Drawing(drawing))
    }

    pub fn button(self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.block(Block::Button {
            label: label.into(),
            message,
            tone,
            enabled: true,
        })
    }

    /// Makes the button just added usable or not. One that is not is faded and answers
    /// nothing. A row has [`Item::enabled`].
    pub fn enabled(mut self, enabled: bool) -> Self {
        if let Some(Block::Button { enabled: now, .. }) =
            self.tree.last_mut().map(|node| &mut node.block)
        {
            *now = enabled;
        }
        self
    }

    /// Choices that may each be on or off: the label, whether it is on and what tapping gives.
    pub fn chips(self, chips: impl IntoIterator<Item = (String, bool, M)>) -> Self {
        let chips = chips
            .into_iter()
            .map(|(label, on, message)| Chip { label, on, message });
        self.block(Block::Chips(chips.collect()))
    }

    /// A line across the page.
    pub fn divider(self) -> Self {
        self.block(Block::Divider)
    }

    /// A value out of 1000 that a finger sets.
    pub fn slider(self, done: u32, changed: fn(u32) -> M) -> Self {
        self.block(Block::Slider { done, changed })
    }

    /// One of a few ways, side by side.
    pub fn segmented<const N: usize>(self, chosen: usize, options: [(&str, M); N]) -> Self {
        let options = options.into_iter().map(|(l, m)| (l.into(), m)).collect();
        self.block(Block::Segmented { chosen, options })
    }

    /// A number stepped down and up.
    pub fn stepper(self, title: &str, value: impl Into<String>, less: M, more: M) -> Self {
        self.block(Block::Stepper {
            title: title.into(),
            value: value.into(),
            less,
            more,
        })
    }

    /// A picture across the page, `height` units tall.
    pub fn picture(self, picture: Image, height: u32, tap: Option<M>) -> Self {
        self.block(Block::Picture {
            picture,
            height,
            tap,
        })
    }

    /// One picture filling what is left, to zoom and move about. The application keeps how far.
    pub fn viewer(
        self,
        picture: Option<Image>,
        zoom: u32,
        moved: (i32, i32),
        gesture: fn(Gesture) -> M,
    ) -> Self {
        self.block(Block::Viewer(Viewer {
            picture,
            zoom,
            moved,
            gesture,
        }))
    }

    /// The way to where this is, each part but the last leading back to it.
    pub fn crumbs(self, parts: impl IntoIterator<Item = (String, M)>) -> Self {
        self.block(Block::Crumbs(parts.into_iter().collect()))
    }

    /// One line to type into. `typed` makes the message for each key.
    pub fn input(self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.block(Block::Input {
            value: value.into(),
            hint: hint.into(),
            typed,
            secret: false,
        })
    }

    /// An [`Page::input`] for what is not to be seen or copied.
    pub fn password(self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.block(Block::Input {
            value: value.into(),
            hint: hint.into(),
            typed,
            secret: true,
        })
    }

    /// Lines to type into, filling what is left of the screen. The keyboard comes up with it.
    pub fn editor(self, value: &str, typed: fn(Typed) -> M) -> Self {
        self.block(Block::Editor {
            value: value.into(),
            typed,
        })
    }

    /// A paragraph, on as many lines as it needs.
    pub fn text(self, text: impl Into<String>) -> Self {
        self.block(Block::Text(text.into()))
    }

    /// A quiet line. Nothing is added for an empty one.
    pub fn note(self, text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() {
            return self;
        }
        self.block(Block::Note(text))
    }

    pub fn progress(self, done: u32) -> Self {
        self.block(Block::Progress(done))
    }

    /// Something is being waited for, and how long it will be is not known. Where it is, use
    /// [`Page::progress`].
    pub fn spinner(self) -> Self {
        self.block(Block::Spinner)
    }

    /// A time of day, its hours and minutes stepped apart. `minutes` count from midnight, and
    /// `set` is given what a step makes of them.
    pub fn time(mut self, minutes: u32, set: impl Fn(u32) -> M) -> Self {
        for (title, value, less, more) in steps::time(minutes) {
            self = self.stepper(title, value, set(less), set(more));
        }
        self
    }

    /// A date, its year, month and day stepped apart. A day the new month lacks becomes its
    /// last.
    pub fn date(mut self, date: Date, set: impl Fn(Date) -> M) -> Self {
        for (title, value, less, more) in steps::date(date) {
            self = self.stepper(title, value, set(less), set(more));
        }
        self
    }

    pub fn empty(self, title: &str, hint: &str) -> Self {
        self.block(Block::Empty {
            title: title.into(),
            hint: hint.into(),
        })
    }
}
