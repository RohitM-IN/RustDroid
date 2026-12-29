//! The toolkit: a screen is described as a tree of rows, columns, lists and controls, each
//! carrying the message to give when it is tapped. One tree both draws the screen and says what
//! was tapped, so an application needs no coordinates.
//!
//! ```ignore
//! fn view(&self) -> View<Msg> {
//!     column(vec![title("Tally"), button("Add one").tap(Msg::Add).height(120)]).pad(36, 0)
//! }
//! fn draw(&self, screen: &mut Screen) {
//!     screen.show(&self.view());
//! }
//! fn tap(&mut self, x: i32, y: i32, _device: &mut Device) {
//!     if let Some(Msg::Add) = self.view().tapped(rd_sdk::area(), x, y) {
//!         self.count += 1;
//!     }
//! }
//! ```
//!
//! - Here: what a tree is made of.
//! - `layout`: where each part goes in the room there is.
//! - `draw`: what each part looks like.

mod draw;
mod layout;

/// How much room a part takes along the row or column it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Length {
    Fixed(u32),
    /// An equal share of what the fixed ones leave.
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind<M> {
    Space,
    Column(Vec<View<M>>, u32),
    Row(Vec<View<M>>, u32),
    /// Items of one height, scrolled so far.
    List {
        items: Vec<View<M>>,
        height: u32,
        gap: u32,
        scroll: u32,
    },
    Label {
        text: String,
        size: f32,
        strong: bool,
        muted: bool,
        align: Align,
        /// Made smaller to fit, rather than cut short.
        shrink: bool,
    },
    Button(String),
    /// A large square button, as on a number pad. An accented one stands out.
    Key {
        label: String,
        accent: bool,
    },
    /// Lines of text, the end kept in view, with a cursor after it.
    Editor(String),
}

/// One part of a screen. `M` is what the application is told when it is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct View<M> {
    kind: Kind<M>,
    length: Length,
    /// Kept clear inside, left and right, then above and below.
    pad: (u32, u32),
    /// Drawn on a card.
    card: bool,
    tap: Option<M>,
    hold: Option<M>,
}

impl<M> View<M> {
    fn of(kind: Kind<M>) -> Self {
        Self {
            kind,
            length: Length::Fill,
            pad: (0, 0),
            card: false,
            tap: None,
            hold: None,
        }
    }

    /// Its height in a column.
    pub fn height(mut self, pixels: u32) -> Self {
        self.length = Length::Fixed(pixels);
        self
    }

    /// Its width in a row.
    pub fn width(mut self, pixels: u32) -> Self {
        self.length = Length::Fixed(pixels);
        self
    }

    pub fn pad(mut self, sides: u32, ends: u32) -> Self {
        self.pad = (sides, ends);
        self
    }

    /// The room between the parts of a row or column.
    pub fn gap(mut self, pixels: u32) -> Self {
        if let Kind::Column(_, gap) | Kind::Row(_, gap) = &mut self.kind {
            *gap = pixels;
        }
        self
    }

    pub fn card(mut self) -> Self {
        self.card = true;
        self
    }

    pub fn tap(mut self, message: M) -> Self {
        self.tap = Some(message);
        self
    }

    pub fn hold(mut self, message: M) -> Self {
        self.hold = Some(message);
        self
    }

    pub fn muted(mut self) -> Self {
        if let Kind::Label { muted, .. } = &mut self.kind {
            *muted = true;
        }
        self
    }

    /// Makes a line too long for its room smaller, as far as can be read, before cutting it.
    pub fn shrink(mut self) -> Self {
        if let Kind::Label { shrink, .. } = &mut self.kind {
            *shrink = true;
        }
        self
    }

    pub fn align(mut self, to: Align) -> Self {
        if let Kind::Label { align, .. } = &mut self.kind {
            *align = to;
        }
        self
    }
}

/// Room left empty.
pub fn space<M>() -> View<M> {
    View::of(Kind::Space)
}

/// Parts one below another.
pub fn column<M>(parts: Vec<View<M>>) -> View<M> {
    View::of(Kind::Column(parts, 0))
}

/// Parts side by side.
pub fn row<M>(parts: Vec<View<M>>) -> View<M> {
    View::of(Kind::Row(parts, 0))
}

/// Rows of equally sized parts, `gap` apart across and down.
pub fn grid<M>(rows: Vec<Vec<View<M>>>, gap: (u32, u32)) -> View<M> {
    let rows = rows
        .into_iter()
        .map(|parts| View::of(Kind::Row(parts, gap.0)))
        .collect();
    View::of(Kind::Column(rows, gap.1))
}

/// Items of one height that scroll. See [`most_scroll`].
pub fn list<M>(items: Vec<View<M>>, height: u32, gap: u32, scroll: u32) -> View<M> {
    View::of(Kind::List {
        items,
        height,
        gap,
        scroll,
    })
}

/// The furthest a list of `count` items scrolls in `room` pixels.
pub fn most_scroll(count: usize, height: u32, gap: u32, room: u32) -> u32 {
    (count as u32 * (height + gap)).saturating_sub(room)
}

/// A line of text, cut short if it is too long for its room.
pub fn label<M>(text: impl Into<String>, size: f32) -> View<M> {
    View::of(Kind::Label {
        text: text.into(),
        size,
        strong: false,
        muted: false,
        align: Align::Start,
        shrink: false,
    })
}

/// A heavier [`label`].
pub fn strong<M>(text: impl Into<String>, size: f32) -> View<M> {
    let mut view = label(text, size);
    if let Kind::Label { strong, .. } = &mut view.kind {
        *strong = true;
    }
    view
}

/// The name at the top of a screen.
pub fn title<M>(text: impl Into<String>) -> View<M> {
    strong(text, 48.0)
}

pub fn button<M>(text: impl Into<String>) -> View<M> {
    View::of(Kind::Button(text.into()))
}

pub fn key<M>(label: impl Into<String>, accent: bool) -> View<M> {
    View::of(Kind::Key {
        label: label.into(),
        accent,
    })
}

pub fn editor<M>(text: impl Into<String>) -> View<M> {
    View::of(Kind::Editor(text.into()))
}
