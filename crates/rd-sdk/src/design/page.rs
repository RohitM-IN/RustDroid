//! A screen: a bar with the title, what goes on it, and what lies over it.

use super::Tone;
use super::dialog::Dialog;
use super::{Drawing, Icon, Id, Tree, Words};
use crate::Typed;

/// A button in the top bar or the bottom one.
#[derive(Debug, Clone)]
pub(crate) struct Action<M> {
    pub(crate) label: String,
    pub(crate) message: M,
    pub(crate) tone: Tone,
    /// Drawn in a circle in place of the words.
    pub(crate) symbol: Option<Icon>,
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
    /// It lies over the page before, and back is a cross.
    pub(crate) modal: bool,
    pub(crate) actions: Vec<Action<M>>,
    pub(crate) tabs: Vec<(String, M)>,
    pub(crate) tab: usize,
    /// The places are in a panel at the side rather than in a row under the title.
    pub(crate) side: bool,
    pub(crate) tree: Tree<M>,
    /// The bottom bar, and which of it is where the user is.
    pub(crate) bar: Vec<Action<M>>,
    pub(crate) chosen: Option<usize>,
    /// A symbol for each place of the bottom bar, if they have them.
    pub(crate) symbols: Vec<Icon>,
    /// What stays over the bottom of the page, above the bar.
    pub(crate) dock: Option<Drawing<M>>,
    /// The round buttons over the bottom of the page.
    pub(crate) rounds: Vec<(Icon, M, Tone)>,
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
            modal: false,
            actions: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            side: false,
            tree: Tree::new(),
            bar: Vec::new(),
            chosen: None,
            symbols: Vec::new(),
            rounds: Vec::new(),
            dock: None,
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

    /// As [`Page::back`], for a page that lies over the one before, such as a form: a cross
    /// closes it and the name is in the middle.
    pub fn close(mut self, message: M) -> Self {
        self.modal = true;
        self.back(message)
    }

    /// The tick that finishes such a page.
    pub fn confirm(mut self, message: M) -> Self {
        self.actions.push(Action {
            label: String::new(),
            message,
            tone: Tone::Usual,
            symbol: Some(Icon::Check),
        });
        self
    }

    /// A magnifying glass in the top bar.
    pub fn search_button(mut self, message: M) -> Self {
        self.actions.push(Action {
            label: String::new(),
            message,
            tone: Tone::Quiet,
            symbol: Some(Icon::Search),
        });
        self
    }

    /// The three dots at the top right, for what is done less often.
    pub fn more(mut self, message: M) -> Self {
        self.actions.push(Action {
            label: String::new(),
            message,
            tone: Tone::Quiet,
            symbol: Some(Icon::More),
        });
        self
    }

    /// A button in the top bar. There is room for two beside a back button.
    pub fn action(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Usual,
            symbol: None,
        });
        self
    }

    /// An [`Page::action`] that cannot be undone.
    pub fn danger(mut self, label: impl Into<String>, message: M) -> Self {
        self.actions.push(Action {
            label: label.into(),
            message,
            tone: Tone::Danger,
            symbol: None,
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
            symbol: None,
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

    /// As [`Page::nav`], with a symbol over each name, on a bar that floats.
    pub fn nav_symbols<const N: usize>(
        mut self,
        chosen: usize,
        places: [(Icon, &str, M); N],
    ) -> Self {
        for (symbol, label, message) in places {
            self.symbols.push(symbol);
            self = self.tool(label, message, Tone::Quiet);
        }
        self.chosen = Some(chosen);
        self
    }

    /// A strip that stays above the bottom bar while the page scrolls, such as a small player.
    /// Its height is in units, and it may be tapped.
    pub fn dock(mut self, drawing: Drawing<M>) -> Self {
        self.dock = Some(drawing);
        self
    }

    /// A round button at the bottom of the page, in the middle with any others: what is done
    /// here. One of [`Tone::Usual`] is the larger.
    pub fn round(mut self, symbol: Icon, message: M, tone: Tone) -> Self {
        self.rounds.push((symbol, message, tone));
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

    /// Puts a question over the page. `None` leaves an open [`Page::dropdown`] as it is.
    pub fn dialog(mut self, dialog: Option<Dialog<M>>) -> Self {
        self.dialog = dialog.or(self.dialog);
        self
    }
}
