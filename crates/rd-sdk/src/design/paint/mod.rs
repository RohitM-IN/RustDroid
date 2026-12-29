//! What a page looks like. Every control is painted by the theme's look.

mod block;
mod dialog;
mod item;
mod scroll;
mod spinner;
mod text;
mod tile;

use self::dialog::dialog;
use self::text::Line;
use self::text::line;
use crate::Rect;
use crate::Screen;
use crate::design::Cache;
use crate::design::DIALOG;
use crate::design::Layout;
use crate::design::TextStyle;
use crate::design::Tone;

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
        let fonts = screen.fonts;
        let units = self.units;
        screen.canvas.fill(units.area, theme.bottom);

        cache.ready(theme, self);
        self.scrolling(screen, focus, pressed, cache);

        let mut brush = screen.brush();
        let skin = theme.look.skin();
        if let Some(back) = self.back {
            skin.button(&mut brush, back, "Back", Tone::Quiet);
        }
        for (area, action) in self.actions.iter().zip(&self.page.actions) {
            skin.button(&mut brush, *area, &action.label, action.tone);
        }
        let (left, width) = units.column();
        let from = self
            .back
            .map_or(left + units.px(16), |b| b.x + b.width + units.px(12));
        let to = self
            .actions
            .first()
            .map_or(left + width - units.px(16), |a| a.x - units.px(8));
        let title = Rect::new(
            from,
            units.area.y + units.px(28),
            to.saturating_sub(from),
            units.px(40),
        );
        let heading = Line {
            text: &self.page.title,
            style: if self.back.is_some() {
                TextStyle::Subtitle
            } else {
                TextStyle::Title
            },
            strong: true,
            colour: theme.text,
            centred: false,
        };
        line(&mut brush, units, title, heading);
        for (at, (area, (label, _))) in self.tabs.iter().zip(&self.page.tabs).enumerate() {
            let tone = if at == self.page.tab {
                Tone::Usual
            } else {
                Tone::Quiet
            };
            skin.button(&mut brush, *area, label, tone);
        }

        for (at, (area, action)) in self.bar.iter().zip(&self.page.bar).enumerate() {
            let on = self.page.chosen == Some(at);
            let tone = if on { Tone::Usual } else { action.tone };
            skin.button(&mut brush, *area, &action.label, tone);
        }
        if !self.page.toast.is_empty() {
            let text = &self.page.toast;
            let size = units.text(skin.design().caption);
            let wide = (fonts.regular.width(text, size) + units.px(32)).min(width);
            let under = self.view.y + self.view.height;
            let pill = Rect::new(
                left + (width - wide) / 2,
                under.saturating_sub(units.px(44)),
                wide,
                units.px(36),
            );
            brush
                .canvas
                .round(pill, units.px(18) as f32, theme.text, 235);
            let words = Line {
                text,
                style: TextStyle::Caption,
                strong: false,
                colour: theme.bottom,
                centred: true,
            };
            line(&mut brush, units, pill, words);
        }
        self.draw_dialog(screen, focus == Some(DIALOG));
    }

    /// Draws only the question, over what is on the screen already.
    pub(crate) fn draw_dialog(&self, screen: &mut Screen, typing: bool) {
        if let (Some(question), Some(at)) = (&self.page.dialog, &self.dialog) {
            dialog(&mut screen.brush(), self.units, question, at, typing);
        }
    }
}
