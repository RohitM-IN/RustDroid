//! A question over a page.

use super::{Tone, Typing};
use crate::Typed;

/// A line to type into: what is in it, its hint and what typing tells.
pub(crate) type Entry<M> = (String, String, Typing<M>);

/// A question over the page. Back, or a tap outside, gives its `cancel`.
///
/// With one choice the two buttons are side by side. With more, the choices are one above
/// another, which makes a menu.
#[derive(Debug, Clone)]
pub struct Dialog<M> {
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) input: Option<Entry<M>>,
    /// What Enter gives in it.
    pub(crate) submit: Option<M>,
    /// Out of 1000, of work under way.
    pub(crate) progress: Option<u32>,
    pub(crate) cancel: (String, M),
    /// What back and a tap outside give, if not the cancel.
    pub(crate) dismiss: Option<M>,
    pub(crate) choices: Vec<(String, M, Tone)>,
}

/// A question with one way to answer it besides cancelling.
pub fn dialog<M>(
    title: impl Into<String>,
    text: impl Into<String>,
    cancel: (&str, M),
    confirm: (&str, M, Tone),
) -> Dialog<M> {
    menu(title, cancel)
        .text(text)
        .choice(confirm.0, confirm.1, confirm.2)
}

/// A list of choices under a title. Add them with [`Dialog::choice`].
pub fn menu<M>(title: impl Into<String>, cancel: (&str, M)) -> Dialog<M> {
    Dialog {
        title: title.into(),
        text: String::new(),
        input: None,
        submit: None,
        progress: None,
        dismiss: None,
        cancel: (cancel.0.into(), cancel.1),
        choices: Vec::new(),
    }
}

impl<M> Dialog<M> {
    /// An explanation under the title, on as many lines as it needs.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn choice(mut self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.choices.push((label.into(), message, tone));
        self
    }

    /// Gives back, and a tap outside, a message of their own: for a question whose cancel
    /// does something that is not to happen by accident.
    pub fn dismiss(mut self, message: M) -> Self {
        self.dismiss = Some(message);
        self
    }

    /// How far a long job has got.
    pub fn progress(mut self, done: u32) -> Self {
        self.progress = Some(done);
        self
    }

    /// One line to type into, as for a name. The keyboard comes up with the dialog.
    #[deprecated(note = "use `field`, which has a cursor")]
    pub fn input(mut self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.input = Some((value.into(), hint.into(), Typing::Keys(typed)));
        self
    }

    /// As [`Dialog::input`], with a cursor a tap moves. `changed` is given the new text.
    pub fn field(mut self, value: &str, hint: &str, changed: fn(String) -> M) -> Self {
        self.input = Some((value.into(), hint.into(), Typing::Whole(changed)));
        self
    }

    /// What Enter gives in the line typed into.
    pub fn submit(mut self, message: M) -> Self {
        self.submit = Some(message);
        self
    }
}
