//! What a touch on a laid out page means.

use super::{DIALOG, Hit, Layout};
use crate::design::Block;

impl<'a, M: Clone> Layout<'a, M> {
    /// The block under a point of the screen.
    fn block_at(&self, x: i32, y: i32) -> Option<usize> {
        if !self.view.contains(x, y) {
            return None;
        }
        let y = y - self.view.y as i32 + self.scroll as i32;
        self.blocks.iter().position(|area| area.contains(x, y))
    }

    pub fn tapped(&self, x: i32, y: i32) -> Option<Hit<M>> {
        let message = |m: &M| Some(Hit::Message(m.clone()));
        // While a question is up, nothing else is touched.
        if let (Some(dialog), Some(at)) = (&self.page.dialog, &self.dialog) {
            if at.input.is_some_and(|a| a.contains(x, y)) {
                return Some(Hit::Focus(DIALOG));
            }
            if let Some(choice) = at.choices.iter().position(|a| a.contains(x, y)) {
                return message(&dialog.choices[choice].1);
            }
            return if at.cancel.contains(x, y) || !at.panel.contains(x, y) {
                message(&dialog.cancel.1)
            } else {
                None
            };
        }
        if self.back.is_some_and(|a| a.contains(x, y)) {
            return self.page.back.as_ref().and_then(message);
        }
        if let Some(at) = self.actions.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.actions[at].message);
        }
        if let Some(at) = self.tabs.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.tabs[at].1);
        }
        let at = self.block_at(x, y)?;
        match &self.page.blocks[at] {
            Block::Item(item) => item.tap.as_ref().and_then(message),
            Block::Button { message: m, .. } => message(m),
            Block::Input { .. } | Block::Editor { .. } => Some(Hit::Focus(at)),
            _ => None,
        }
    }

    /// The block under a finger that would answer it, to be drawn as pressed.
    pub fn touched(&self, x: i32, y: i32) -> Option<usize> {
        if self.dialog.is_some() {
            return None;
        }
        let at = self.block_at(x, y)?;
        let answers = match &self.page.blocks[at] {
            Block::Item(item) => item.tap.is_some(),
            Block::Button { .. } => true,
            _ => false,
        };
        answers.then_some(at)
    }

    /// The message of what a finger is resting on.
    pub fn held(&self, x: i32, y: i32) -> Option<M> {
        if self.dialog.is_some() {
            return None;
        }
        match &self.page.blocks[self.block_at(x, y)?] {
            Block::Item(item) => item.hold.clone(),
            _ => None,
        }
    }
}
