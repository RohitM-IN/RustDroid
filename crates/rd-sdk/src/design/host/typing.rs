//! What is typed into.

use super::{App, Host};
use crate::Typed;
use crate::design::layout::PAGE;
use crate::design::{Block, DIALOG, Hit, Id, Page, Typing, edit};

pub(super) fn typed_into<M>(page: &Page<M>, at: usize) -> Option<Typing<M>> {
    if at == DIALOG {
        let input = page.dialog.as_ref()?.input.as_ref();
        return input.map(|input| input.2);
    }
    if at == PAGE {
        return page.keys.as_ref().map(|keys| Typing::Keys(keys.typed));
    }
    match &page.tree.get(at)?.block {
        Block::Input { typed, .. } | Block::Editor { typed, .. } => Some(*typed),
        _ => None,
    }
}

/// What holds the cursor when `at` is typed into.
pub(super) fn id_of<M>(page: &Page<M>, at: usize) -> Option<Id> {
    if at == DIALOG {
        return Some(Id::DIALOG);
    }
    page.tree.get(at).map(|node| node.id)
}

/// The text at `at`, whether it is secret, and whether it has lines.
pub(super) fn text_of<M>(page: &Page<M>, at: usize) -> Option<(&str, bool, bool)> {
    if at == DIALOG {
        let input = page.dialog.as_ref()?.input.as_ref()?;
        return Some((&input.0, false, false));
    }
    match &page.tree.get(at)?.block {
        Block::Input { value, secret, .. } => Some((value, *secret, false)),
        Block::Editor { value, .. } => Some((value, false, true)),
        _ => None,
    }
}

/// What Enter gives at `at`, if it is not typed.
fn submit_of<M: Clone>(page: &Page<M>, at: usize) -> Option<M> {
    if at == DIALOG {
        return page.dialog.as_ref()?.submit.clone();
    }
    match &page.tree.get(at)?.block {
        Block::Input { submit, .. } => submit.clone(),
        _ => None,
    }
}

impl<A: App> Host<A> {
    /// Where the cursor was put in the block `at`, if it was.
    pub(super) fn caret_in(&self, page: &Page<A::Msg>, at: usize) -> Option<usize> {
        let id = id_of(page, at)?;
        self.caret
            .filter(|(of, _)| *of == id)
            .map(|(_, caret)| caret)
    }

    /// What is selected in the block `at`, if anything is.
    pub(super) fn picked_in(&self, page: &Page<A::Msg>, at: usize) -> Option<(usize, usize)> {
        let id = id_of(page, at)?;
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
        let (Some(Typing::Whole(_)), Some(id)) = (typed_into(page, at), id_of(page, at)) else {
            return false;
        };
        let Some((value, secret, _)) = text_of(page, at) else {
            return false;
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
        self.focus = Some(id);
        self.caret = Some((id, picked.end));
        self.picked = (!picked.is_empty()).then_some((id, picked.start, picked.end));
        true
    }

    /// The byte of the text being typed into that is under a point, and which block it is.
    fn under(&self, page: &Page<A::Msg>, x: i32, y: i32) -> Option<(usize, usize)> {
        let at = self.focused(page)?;
        let layout = self.lay(page);
        if !matches!(layout.tapped(x, y), Some(Hit::Focus(found)) if found == at) {
            return None;
        }
        let fonts = crate::fonts();
        let caret = layout
            .cursor(self.caret_in(page, at))
            .caret_at(&fonts, x, y)?;
        Some((at, caret))
    }

    /// The other end of the selection, if a finger came down at one of its ends.
    pub(super) fn end_at(&self, page: &Page<A::Msg>, x: i32, y: i32) -> Option<usize> {
        self.picked?;
        let (at, caret) = self.under(page, x, y)?;
        let (from, to) = self.picked_in(page, at)?;
        // Near enough is within a character or so.
        let near = |end: usize| end.abs_diff(caret) <= 2;
        if near(to) {
            Some(from)
        } else {
            near(from).then_some(to)
        }
    }

    /// Selects from `fixed` to what is under a finger.
    pub(super) fn stretch(&mut self, fixed: usize, x: i32, y: i32) {
        let page = self.app.page();
        let Some((at, caret)) = self.under(&page, x, y) else {
            return;
        };
        if let Some(id) = id_of(&page, at) {
            self.picked = Some((id, fixed.min(caret), fixed.max(caret)));
            self.caret = Some((id, caret));
        }
    }

    /// What a key makes of the block `at`: a message, if it changes anything.
    pub(super) fn key(&mut self, page: &Page<A::Msg>, at: usize, typed: Typed) -> Option<A::Msg> {
        if typed == Typed::Enter
            && let Some(submit) = submit_of(page, at)
        {
            return Some(submit);
        }
        let changed = match typed_into(page, at)? {
            Typing::Keys(make) => return Some(make(typed)),
            Typing::Whole(changed) => changed,
        };
        let id = id_of(page, at)?;
        let (value, _, lines) = text_of(page, at)?;
        let caret = self.caret_in(page, at).unwrap_or(value.len());
        let (value, caret) = match self.picked_in(page, at) {
            Some((from, to)) => edit::replace(value, from..to, typed, lines)?,
            None => edit::apply(value, caret, typed, lines)?,
        };
        self.picked = None;
        self.caret = Some((id, caret));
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
