//! What is typed into.

use super::{App, Host};
use crate::Typed;
use crate::design::layout::PAGE;
use crate::design::{Block, DIALOG, Id, Page};

pub(super) fn typed_into<M>(page: &Page<M>, at: usize) -> Option<fn(Typed) -> M> {
    if at == DIALOG {
        return page.dialog.as_ref()?.input.as_ref().map(|input| input.2);
    }
    if at == PAGE {
        return page.keys.as_ref().map(|keys| keys.typed);
    }
    match &page.tree.get(at)?.block {
        Block::Input { typed, .. } | Block::Editor { typed, .. } => Some(*typed),
        _ => None,
    }
}

impl<A: App> Host<A> {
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
