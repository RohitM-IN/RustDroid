//! A screen: a bar with the title, what goes on it, and what lies over it.

use super::Block;
use super::Tone;
use super::dialog::Dialog;
use crate::Typed;

/// A button in the top bar or the bottom one.
#[derive(Debug, Clone)]
pub(crate) struct Action<M> {
    pub(crate) label: String,
    pub(crate) message: M,
    pub(crate) tone: Tone,
}

/// Keys that go to the page itself rather than to a box on it.
#[derive(Debug, Clone)]
pub(crate) struct Keys<M> {
    pub(crate) typed: fn(Typed) -> M,
    pub(crate) multiline: bool,
}

/// Everything on a screen: a bar with the title, then blocks, one below another.
#[derive(Debug, Clone)]
pub struct Page<M> {
    pub(crate) title: String,
    /// Another one starts at its top.
    pub(crate) key: String,
    pub(crate) back: Option<M>,
    pub(crate) actions: Vec<Action<M>>,
    pub(crate) tabs: Vec<(String, M)>,
    pub(crate) tab: usize,
    pub(crate) blocks: Vec<Block<M>>,
    /// The bottom bar, and which of it is where the user is.
    pub(crate) bar: Vec<Action<M>>,
    pub(crate) chosen: Option<usize>,
    pub(crate) toast: String,
    pub(crate) keys: Option<Keys<M>>,
    /// The block typed into before any is chosen.
    pub(crate) focus: Option<usize>,
    pub(crate) dialog: Option<Dialog<M>>,
}

impl<M> Page<M> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            key: String::new(),
            back: None,
            actions: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            blocks: Vec::new(),
            bar: Vec::new(),
            chosen: None,
            toast: String::new(),
            keys: None,
            focus: None,
            dialog: None,
        }
    }

    /// What tells this page from another, instead of its title: a page starts at its top only
    /// when this changes.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Shows a way back, which the back gesture takes too.
    pub fn back(mut self, message: M) -> Self {
        self.back = Some(message);
        self
    }

    /// A button in the top bar. There is room for two beside a back button.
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

    /// Something to do with what is on the page, in a bar that stays at the bottom.
    pub fn tool(mut self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.bar.push(Action {
            label: label.into(),
            message,
            tone,
        });
        self
    }

    /// The places of an application, in the bottom bar, the `chosen` one marked.
    pub fn nav<const N: usize>(mut self, chosen: usize, places: [(&str, M); N]) -> Self {
        for (label, message) in places {
            self = self.tool(label, message, Tone::Quiet);
        }
        self.chosen = Some(chosen);
        self
    }

    /// A passing word, over the bottom of the page. The application takes it away.
    pub fn toast(mut self, text: impl Into<String>) -> Self {
        self.toast = text.into();
        self
    }

    /// Brings up the keyboard for the page itself, as an editor the application draws needs.
    pub fn typing(mut self, multiline: bool, typed: fn(Typed) -> M) -> Self {
        self.keys = Some(Keys { typed, multiline });
        self
    }

    /// Brings up the keyboard for the box just added, without it being tapped first.
    pub fn focus(mut self) -> Self {
        self.focus = self.blocks.len().checked_sub(1);
        self
    }

    pub(crate) fn dialog_is_up(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn dialog(mut self, dialog: Option<Dialog<M>>) -> Self {
        self.dialog = dialog;
        self
    }
}
