//! Where in its text a finger puts the cursor.

use super::Layout;
use crate::Fonts;
use crate::design::{Block, edit};
use rd_ui::skin::{Look, TextStyle, field_inset, field_window};

impl<M: Clone> Layout<'_, M> {
    /// The byte of the text under a point of the screen, if a field or an editor is there.
    pub(in crate::design) fn caret_at(&self, fonts: &Fonts, x: i32, y: i32) -> Option<usize> {
        // The line of a dialog, over everything.
        if let (Some(dialog), Some(at)) = (&self.page.dialog, &self.dialog) {
            let area = at.input.filter(|area| area.contains(x, y))?;
            let value = &dialog.input.as_ref()?.0;
            let x = x - area.x as i32;
            return Some(self.field_caret(fonts, value, false, area.width, x));
        }
        let (at, x, y) = self.block_at(x, y)?;
        let width = self.blocks[at].width;
        let body = Look::default().skin().design().size(TextStyle::Body);
        let font = &fonts.regular;
        match &self.nodes[at].block {
            Block::Input { value, secret, .. } => {
                Some(self.field_caret(fonts, value, *secret, width, x))
            }
            Block::Editor { value, .. } => {
                let lines = self.editor_lines(fonts, value, self.blocks[at], self.caret);
                let step = self.units.px(24).max(1);
                let row = (y - self.units.px(12) as i32).max(0) as u32 / step;
                let line = (lines.first + row as usize).min(lines.all.len() - 1);
                let range = lines.all[line].clone();
                let size = self.units.text(body);
                let x = (x - self.units.px(16) as i32).max(0) as u32;
                let measure = |t: &str| font.width(t, size);
                let hit = range.start + edit::nearest(&value[range], x, measure);
                Some(hit.min(lines.end_of(value, line)))
            }
            _ => None,
        }
    }

    /// The byte of a one line field's text `x` pixels into it, `width` pixels wide.
    fn field_caret(&self, fonts: &Fonts, value: &str, secret: bool, width: u32, x: i32) -> usize {
        let dots;
        let shown = if secret {
            dots = "•".repeat(value.chars().count());
            &dots
        } else {
            value
        };
        let body = Look::default().skin().design().size(TextStyle::Body);
        let size = crate::sizedf(body);
        let measure = |t: &str| fonts.regular.width(t, size);
        let caret = self.caret.map_or(value.len(), |c| edit::boundary(value, c));
        // The same place, in what is shown.
        let caret = if secret {
            value[..caret].chars().count() * '•'.len_utf8()
        } else {
            caret
        };
        let room = width.saturating_sub(field_inset() * 2);
        let window = field_window(shown, caret, room, measure);
        let x = (x - field_inset() as i32).max(0) as u32;
        let hit = window.start + edit::nearest(&shown[window], x, measure);
        if !secret {
            return hit;
        }
        let before = shown[..hit].chars().count();
        value
            .char_indices()
            .nth(before)
            .map_or(value.len(), |(at, _)| at)
    }

    /// The lines of an editor in `area`, showing the cursor's.
    pub(in crate::design) fn editor_lines(
        &self,
        fonts: &Fonts,
        value: &str,
        area: crate::Rect,
        caret: Option<usize>,
    ) -> edit::Lines {
        let body = Look::default().skin().design().size(TextStyle::Body);
        let size = self.units.text(body);
        let room = area.height.saturating_sub(self.units.px(24)) / self.units.px(24).max(1);
        let width = area.width.saturating_sub(self.units.px(32));
        let caret = caret.map_or(value.len(), |c| edit::boundary(value, c));
        edit::Lines::new(value, width, room as usize, caret, |t| {
            fonts.regular.width(t, size)
        })
    }
}
