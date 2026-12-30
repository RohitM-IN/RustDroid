//! The keyboard: what is typed, and what it is asked to show.

use super::App;
use super::Host;
use super::typing;
use crate::Keys;
use crate::design::Block;
use crate::design::edit;
use crate::design::layout::PAGE;

impl<A: App> Host<A> {
    /// Which keys the box typed into asks for.
    pub(super) fn shown_keys(&self) -> Keys {
        let page = self.app.page();
        let node = self.focused(&page).and_then(|at| page.tree.get(at));
        match node.map(|n| &n.block) {
            Some(Block::Input { keys, .. }) => *keys,
            _ => Keys::Text,
        }
    }

    /// What copying takes: the selection, or all. Nothing of a secret.
    pub(super) fn copied(&self) -> Option<String> {
        let page = self.app.page();
        let at = self.focused(&page)?;
        if at == PAGE {
            return None;
        }
        let (value, secret, _) = typing::text_of(&page, at)?;
        if secret {
            return None;
        }
        Some(match self.picked_in(&page, at) {
            Some((from, to)) => {
                let (from, to) = (edit::boundary(value, from), edit::boundary(value, to));
                value[from..to].to_owned()
            }
            None => value.to_owned(),
        })
    }

    /// Whether what is typed into takes more than one line.
    pub(super) fn takes_lines(&self) -> bool {
        let page = self.app.page();
        let at = self.focused(&page);
        at.is_some_and(|at| {
            matches!(
                page.tree.get(at).map(|n| &n.block),
                Some(Block::Editor { .. })
            ) || (at == PAGE && page.keys.as_ref().is_some_and(|keys| keys.multiline))
        })
    }
}
