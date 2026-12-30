//! A screen: a bar with the title, what goes on it, and what lies over it.

use super::Tone;
use super::dialog::Dialog;
use super::{Id, Tree, Words};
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

/// Everything on a screen: a bar with the title, then a tree of nodes, one below another.
#[derive(Debug, Clone)]
pub struct Page<M> {
    pub(crate) title: String,
    pub(crate) words: &'static Words,
    /// Another one starts at its top.
    pub(crate) key: String,
    pub(crate) back: Option<M>,
    pub(crate) actions: Vec<Action<M>>,
    pub(crate) tabs: Vec<(String, M)>,
    pub(crate) tab: usize,
    /// The places are in a panel at the side rather than in a row under the title.
    pub(crate) side: bool,
    pub(crate) tree: Tree<M>,
    /// The bottom bar, and which of it is where the user is.
    pub(crate) bar: Vec<Action<M>>,
    pub(crate) chosen: Option<usize>,
    pub(crate) toast: String,
    /// What the passing word offers to do.
    pub(crate) offer: Option<(String, M)>,
    /// The one thing most often done here, afloat over the page.
    pub(crate) floating: Option<(String, M)>,
    /// How many new things wait at places of the bottom bar.
    pub(crate) badges: Vec<(usize, u32)>,
    pub(crate) keys: Option<Keys<M>>,
    /// What is typed into before any is chosen.
    pub(crate) focus: Option<Id>,
    pub(crate) dialog: Option<Dialog<M>>,
    /// What back, and a tap outside the sheet, give while one is up.
    pub(crate) lowered: Option<M>,
    /// Whether what pulling down asked for is under way, and what it asks.
    pub(crate) refresh: Option<(bool, M)>,
}

impl<M> Page<M> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            words: &Words::ENGLISH,
            key: String::new(),
            back: None,
            actions: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            side: false,
            tree: Tree::new(),
            bar: Vec::new(),
            chosen: None,
            toast: String::new(),
            offer: None,
            floating: None,
            badges: Vec::new(),
            keys: None,
            focus: None,
            dialog: None,
            lowered: None,
            refresh: None,
        }
    }

    /// The language of what the system writes on the page. Say so before adding parts.
    pub fn language(mut self, words: &'static Words) -> Self {
        self.words = words;
        self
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

    /// The places of an application, in a panel that a button at the top left slides in: for
    /// more of them than sit well side by side. The `chosen` one is marked, and its name heads
    /// the page. It takes the place of [`Page::tabs`].
    pub fn drawer<const N: usize>(mut self, chosen: usize, places: [(&str, M); N]) -> Self {
        self = self.tabs(chosen, places);
        self.side = true;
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

    /// A passing word with one thing to do about it, such as undo. The application takes it
    /// away.
    pub fn snackbar(
        mut self,
        text: impl Into<String>,
        label: impl Into<String>,
        message: M,
    ) -> Self {
        self.toast = text.into();
        self.offer = Some((label.into(), message));
        self
    }

    /// A button afloat over the bottom right of the page, for the thing most often done here.
    pub fn floating(mut self, label: impl Into<String>, message: M) -> Self {
        self.floating = Some((label.into(), message));
        self
    }

    /// Marks a place of the bottom bar, from 0, with how many new things are there. Nothing
    /// is shown for none.
    pub fn badge(mut self, place: usize, count: u32) -> Self {
        if count > 0 {
            self.badges.push((place, count));
        }
        self
    }

    /// Brings up the keyboard for the page itself, as an editor the application draws needs.
    pub fn typing(mut self, multiline: bool, typed: fn(Typed) -> M) -> Self {
        self.keys = Some(Keys { typed, multiline });
        self
    }

    /// Brings up the keyboard for the box just added, without it being tapped first.
    pub fn focus(mut self) -> Self {
        self.focus = self.tree.last_mut().map(|node| node.id);
        self
    }

    /// Pulling the page down from its top gives `message`. While `busy`, a spinner shows for
    /// what was asked.
    pub fn refresh(mut self, busy: bool, message: M) -> Self {
        self.refresh = Some((busy, message));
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
