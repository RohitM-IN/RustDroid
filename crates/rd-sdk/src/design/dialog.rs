//! A question over a page.

use super::Tone;

/// A question over the page. Back, or a tap outside, gives its `cancel`.
#[derive(Debug, Clone)]
pub struct Dialog<M> {
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) cancel: (String, M),
    pub(crate) confirm: (String, M, Tone),
}

pub fn dialog<M>(
    title: impl Into<String>,
    text: impl Into<String>,
    cancel: (&str, M),
    confirm: (&str, M, Tone),
) -> Dialog<M> {
    Dialog {
        title: title.into(),
        text: text.into(),
        cancel: (cancel.0.into(), cancel.1),
        confirm: (confirm.0.into(), confirm.1, confirm.2),
    }
}
