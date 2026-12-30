//! What a page looks like. Every control is painted by the theme's look.

mod block;
mod dialog;
mod foot;
mod header;
mod item;
mod menu;
mod scroll;
mod spinner;
mod text;
mod tile;

use self::dialog::dialog;
use crate::Rect;
use crate::Screen;
use crate::design::Cache;
use crate::design::DIALOG;
use crate::design::Layout;

impl<M: Clone> Layout<'_, M> {
    /// Draws the page, with `focus` the block being typed into and `pressed` the one under a
    /// finger, as [`Layout::touched`] gives it.
    pub fn draw(
        &self,
        screen: &mut Screen,
        focus: Option<usize>,
        pressed: Option<(usize, usize)>,
        cache: &mut Cache,
    ) {
        let theme = screen.theme;
        let units = self.units;
        screen.canvas.fill(units.area, theme.bottom);

        cache.ready(theme, self);
        self.scrolling(screen, focus, pressed, cache);

        let mut brush = screen.brush();
        self.header(&mut brush);
        self.foot(&mut brush);
        self.draw_menu(screen);
        self.draw_dialog(screen, focus == Some(DIALOG));
    }

    /// Draws only the question, over what is on the screen already.
    pub(crate) fn draw_dialog(&self, screen: &mut Screen, typing: bool) {
        if let (Some(question), Some(at)) = (&self.page.dialog, &self.dialog) {
            let cursor = typing.then_some((self.caret, self.picked));
            dialog(&mut screen.brush(), self.units, question, at, cursor);
        }
    }
}

/// A spinner in `area`, over what is there, after `turn` steps.
pub(super) fn spin(screen: &mut Screen, area: Rect, turn: u32) {
    let units = crate::design::Units::of(crate::area());
    spinner::spinner(&mut screen.brush(), units, area, turn % 8);
}
