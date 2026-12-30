//! What is typed into.

use super::{App, Host};
use crate::Typed;
use crate::design::layout::PAGE;
use crate::design::{Block, DIALOG, Hit, Id, Page, Typing, edit};

pub(super) fn typed_into<M>(page: &Page<M>, at: usize) -> Option<Typing<M>> {
    if at == DIALOG {
        let input = page.dialog.as_ref()?.input.as_ref();
        return input.map(|input| Typing::Keys(input.2));
    }
    if at == PAGE {
        return page.keys.as_ref().map(|keys| Typing::Keys(keys.typed));
    }
    match &page.tree.get(at)?.block {
        Block::Input { typed, .. } | Block::Editor { typed, .. } => Some(*typed),
        _ => None,
    }
}

impl<A: App> Host<A> {
    /// Where the cursor was put in the block `at`, if it was.
    pub(super) fn caret_in(&self, page: &Page<A::Msg>, at: usize) -> Option<usize> {
        let id = page.tree.get(at)?.id;
        self.caret
            .filter(|(of, _)| *of == id)
            .map(|(_, caret)| caret)
    }

    /// What is selected in the block `at`, if anything is.
    pub(super) fn picked_in(&self, page: &Page<A::Msg>, at: usize) -> Option<(usize, usize)> {
        let id = page.tree.get(at)?.id;
        let (_, from, to) = self.picked.filter(|(of, ..)| *of == id)?;
        Some((from, to))
    }

    /// Selects the word under a finger resting on a field with a cursor, or all of it if
    /// some is selected already. `false` if there is no such field there.
    pub(super) fn select(&mut self, page: &Page<A::Msg>, x: i32, y: i32) -> bool {
        let layout = self.lay(page);
        let Some(Hit::Focus(at)) = layout.tapped(x, y) else {
            return false;
        };
        let (Some(Typing::Whole(_)), Some(node)) = (typed_into(page, at), page.tree.get(at)) else {
            return false;
        };
        let (value, secret) = match &node.block {
            Block::Input { value, secret, .. } => (value, *secret),
            Block::Editor { value, .. } => (value, false),
            _ => return false,
        };
        let shown = (self.focused(page) == Some(at))
            .then(|| self.caret_in(page, at))
            .flatten();
        let fonts = crate::fonts();
        let caret = layout.cursor(shown).caret_at(&fonts, x, y);
        // A secret is selected whole, as its words are not to be seen.
        let picked = if secret || self.picked_in(page, at).is_some() {
            0..value.len()
        } else {
            edit::word(value, caret.unwrap_or(value.len()))
        };
        self.focus = Some(node.id);
        self.caret = Some((node.id, picked.end));
        self.picked = (!picked.is_empty()).then_some((node.id, picked.start, picked.end));
        true
    }

    /// What a key makes of the block `at`: a message, if it changes anything.
    pub(super) fn key(&mut self, page: &Page<A::Msg>, at: usize, typed: Typed) -> Option<A::Msg> {
        if typed == Typed::Enter
            && let Some(Block::Input {
                submit: Some(submit),
                ..
            }) = page.tree.get(at).map(|node| &node.block)
        {
            return Some(submit.clone());
        }
        let changed = match typed_into(page, at)? {
            Typing::Keys(make) => return Some(make(typed)),
            Typing::Whole(changed) => changed,
        };
        let node = page.tree.get(at)?;
        let (value, lines) = match &node.block {
            Block::Input { value, .. } => (value, false),
            Block::Editor { value, .. } => (value, true),
            _ => return None,
        };
        let caret = self.caret_in(page, at).unwrap_or(value.len());
        let (value, caret) = match self.picked_in(page, at) {
            Some((from, to)) => edit::replace(value, from..to, typed, lines)?,
            None => edit::apply(value, caret, typed, lines)?,
        };
        self.picked = None;
        self.caret = Some((node.id, caret));
        Some(changed(value))
    }

    /// The block being typed into: the one chosen, or else an editor, which asks for it.
    pub(super) fn focused(&self, page: &Page<A::Msg>) -> Option<usize> {
        if page.dialog.is_some() {
            return typed_into(page, DIALOG).map(|_| DIALOG);
        }
        // The side panel is over what would be typed into.
        if self.motion.is_open() {
            return None;
        }
        if page.keys.is_some() {
            return Some(PAGE);
        }
        let place = |id: Option<Id>| id.and_then(|id| page.tree.position(id));
        let chosen = place(self.focus).filter(|&at| typed_into(page, at).is_some());
        chosen.or_else(|| place(page.focus)).or_else(|| {
            let mut nodes = page.tree.walk();
            nodes.position(|n| matches!(n.block, Block::Editor { .. }))
        })
    }
}
