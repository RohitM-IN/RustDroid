//! What a view is, and why a change to one was not made.

/// What a view is known by. Its maker chooses it.
pub type Tag = u32;

/// The view that is there from the start, and holds all that is shown.
pub const ROOT: Tag = 0;

/// What a view shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A box, which shows nothing of its own without a colour.
    Box { colour: Option<u32>, radius: u32 },
    /// Text from the top left, a line for each line of it. The maker measures and breaks it.
    Text {
        text: String,
        size: f32,
        colour: u32,
        strong: bool,
    },
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// There is no view by that tag.
    Unknown(Tag),
    /// There is one already.
    Taken(Tag),
    /// It is held by another view, or would come to hold itself.
    Held(Tag),
    /// The view named does not hold it.
    NotHeld(Tag),
}
