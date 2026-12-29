//! What a screen is made of.

use super::Tone;
use super::dialog::Dialog;
use super::item::Item;
use crate::Typed;

/// A button in the top bar.
#[derive(Debug, Clone)]
pub(crate) struct Action<M> {
    pub(crate) label: String,
    pub(crate) message: M,
    pub(crate) tone: Tone,
}

#[derive(Debug, Clone)]
pub(crate) enum Block<M> {
    Header(String),
    /// Room between groups.
    Gap,
    Item(Item<M>),
    Button {
        label: String,
        message: M,
        tone: Tone,
    },
    /// One line of typed text.
    Input {
        value: String,
        hint: String,
        typed: fn(Typed) -> M,
    },
    /// Lines of typed text, filling the rest of the screen.
    Editor {
        value: String,
        typed: fn(Typed) -> M,
    },
    /// A paragraph.
    Text(String),
    /// A quiet line, such as how saving went.
    Note(String),
    /// Out of 1000.
    Progress(u32),
    /// Said where there is nothing to list.
    Empty {
        title: String,
        hint: String,
    },
}

/// Everything on a screen: a bar with the title, then blocks, one below another.
#[derive(Debug, Clone)]
pub struct Page<M> {
    pub(crate) title: String,
    pub(crate) back: Option<M>,
    pub(crate) actions: Vec<Action<M>>,
    pub(crate) tabs: Vec<(String, M)>,
    pub(crate) tab: usize,
    pub(crate) blocks: Vec<Block<M>>,
    pub(crate) dialog: Option<Dialog<M>>,
}

impl<M> Page<M> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            back: None,
            actions: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            blocks: Vec::new(),
            dialog: None,
        }
    }

    /// Shows a way back, which the back gesture takes too.
    pub fn back(mut self, message: M) -> Self {
        self.back = Some(message);
        self
    }

    /// A button in the bar. There is room for two beside a back button.
    pub fn action(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Usual,
        });
        self
    }

    /// An [`Page::action`] that cannot be undone.
    pub fn danger(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Danger,
        });
        self
    }

    /// Ways of looking at the same thing, the `chosen` one marked.
    pub fn tabs<const N: usize>(mut self, chosen: usize, tabs: [(&str, M); N]) -> Self {
        self.tabs = tabs
            .into_iter()
            .map(|(label, message)| (label.into(), message))
            .collect();
        self.tab = chosen;
        self
    }

    pub fn dialog(mut self, dialog: Option<Dialog<M>>) -> Self {
        self.dialog = dialog;
        self
    }
}
