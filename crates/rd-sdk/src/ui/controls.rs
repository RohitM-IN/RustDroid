//! Parts that show something or are used.

use super::view::Align;
use super::view::Kind;
use super::view::View;
use super::{TextStyle, Tone};
use crate::Picture;
use std::rc::Rc;

/// A line of text, cut short if it is too long for its room.
pub fn label<M>(text: impl Into<String>, style: TextStyle) -> View<M> {
    View::of(Kind::Label {
        text: text.into(),
        style,
        strong: false,
        muted: false,
        tone: Tone::Usual,
        align: Align::Start,
        shrink: false,
    })
}

/// A heavier [`label`].
pub fn strong<M>(text: impl Into<String>, style: TextStyle) -> View<M> {
    let mut view = label(text, style);
    if let Kind::Label { strong, .. } = &mut view.kind {
        *strong = true;
    }
    view
}

/// The name at the top of a screen.
pub fn title<M>(text: impl Into<String>) -> View<M> {
    strong(text, TextStyle::Title)
}

pub fn button<M>(text: impl Into<String>) -> View<M> {
    View::of(Kind::Button(text.into(), Tone::Usual))
}

pub fn key<M>(label: impl Into<String>, accent: bool) -> View<M> {
    View::of(Kind::Key {
        label: label.into(),
        accent,
    })
}

pub fn field<M>(text: impl Into<String>, hint: impl Into<String>, typing: bool) -> View<M> {
    View::of(Kind::Field {
        text: text.into(),
        hint: hint.into(),
        typing,
    })
}

/// How far something has got, out of 1000.
pub fn progress<M>(done: u32) -> View<M> {
    View::of(Kind::Bar { done, knob: 0 })
}

/// A value out of 1000 that a finger sets. Give it a message with [`View::tap`], find it with
/// [`View::area_of`] and follow the finger with [`crate::ui::along`].
pub fn slider<M>(done: u32, knob: u32) -> View<M> {
    View::of(Kind::Bar { done, knob })
}

pub fn picture<M>(picture: Rc<Picture>) -> View<M> {
    View::of(Kind::Picture(picture))
}

pub fn editor<M>(text: impl Into<String>) -> View<M> {
    View::of(Kind::Editor(text.into()))
}
