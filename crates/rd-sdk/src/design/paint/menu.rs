//! The side panel.

use super::text::{Line, line};
use crate::design::{Layout, TextStyle};
use crate::{Canvas, Rect, Screen};
use rd_ui::skin::Brush;

impl<M: Clone> Layout<'_, M> {
    /// The side panel, over the page, which it dims.
    pub(super) fn draw_menu(&self, screen: &mut Screen) {
        let Some(panel) = self.panel else {
            return;
        };
        let (theme, fonts, units) = (screen.theme, screen.fonts, self.units);
        let shade = (150 * self.slid / 1000) as u8;
        screen.canvas.round(units.area, 0.0, 0, shade);

        let mut own = Canvas::new(panel.width, panel.height);
        let whole = Rect::new(0, 0, panel.width, panel.height);
        own.fill(whole, theme.bottom);
        own.round(whole, 0.0, theme.card, theme.card_alpha);
        let mut brush = Brush {
            canvas: &mut own,
            fonts,
            theme,
        };
        let name = Line {
            text: &self.page.title,
            style: TextStyle::Title,
            strong: true,
            colour: theme.text,
            centred: false,
        };
        let top = Rect::new(
            units.px(28),
            units.px(28),
            panel.width.saturating_sub(units.px(40)),
            units.px(40),
        );
        line(&mut brush, units, top, name);
        for (at, (row, (label, _))) in self.tabs.iter().zip(&self.page.tabs).enumerate() {
            if row.height == 0 {
                continue;
            }
            let row = Rect::new(row.x - panel.x, row.y - panel.y, row.width, row.height);
            let on = at == self.page.tab;
            if on {
                let round = row.height as f32 / 2.0;
                brush.canvas.round(row, round, theme.accent, 56);
                let mark = Rect::new(
                    row.x + units.px(14),
                    row.y + units.px(16),
                    units.px(4),
                    units.px(20),
                );
                brush
                    .canvas
                    .round(mark, units.px(2) as f32, theme.accent, 255);
            }
            let words = Line {
                text: label,
                style: TextStyle::Body,
                strong: on,
                colour: if on { theme.accent } else { theme.text },
                centred: false,
            };
            let inside = Rect::new(
                row.x + units.px(32),
                row.y,
                row.width.saturating_sub(units.px(44)),
                row.height,
            );
            line(&mut brush, units, inside, words);
        }
        screen
            .canvas
            .slide_in(&own, panel.width * self.slid / 1000, panel.y);
    }
}
