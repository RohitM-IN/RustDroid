//! What a page looks like. Every control is painted by the theme's look.

mod block;
mod dialog;
mod item;
mod text;

use self::block::block;
use self::dialog::dialog;
use self::text::Line;
use self::text::line;
use crate::Canvas;
use crate::Rect;
use crate::Screen;
use crate::design::Cache;
use crate::design::DIALOG;
use crate::design::Layout;
use crate::design::TextStyle;
use crate::design::Tone;
use crate::design::cache::Seen;
use rd_ui::skin::Brush;

impl<M: Clone> Layout<'_, M> {
    /// Draws the page, with `focus` the block being typed into and `pressed` the one under a
    /// finger.
    pub fn draw(
        &self,
        screen: &mut Screen,
        focus: Option<usize>,
        pressed: Option<usize>,
        cache: &mut Cache,
    ) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let units = self.units;
        let view = self.view;
        screen.canvas.fill(units.area, theme.bottom);

        // Each block is drawn by itself, once, and copied in, cut off where the scrolling part
        // ends.
        cache.ready(theme, self);
        let tops = self.blocks.iter().zip(&self.page.blocks);
        for (at, (area, part)) in tops.enumerate() {
            let y = view.y as i32 + area.y as i32 - self.scroll as i32;
            if y + area.height as i32 <= view.y as i32 || y >= (view.y + view.height) as i32 {
                continue;
            }
            let focused = focus == Some(at);
            let pressed = pressed == Some(at);
            let seen = Seen::of(part, (area.width, area.height), focused, pressed);
            let said = &self.words[at];
            let picture = cache.picture(seen, || {
                let mut own = Canvas::new(area.width, area.height);
                let whole = Rect::new(0, 0, area.width, area.height);
                own.fill(whole, theme.bottom);
                let mut brush = Brush {
                    canvas: &mut own,
                    fonts,
                    theme,
                };
                block(&mut brush, units, whole, part, said, focused, pressed);
                own
            });
            let canvas = &mut screen.canvas;
            canvas.blit(picture, area.x, y, view.y, view.y + view.height);
        }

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

        if let (Some(question), Some(at)) = (&self.page.dialog, &self.dialog) {
            dialog(&mut brush, units, question, at, focus == Some(DIALOG));
        }
    }
}
