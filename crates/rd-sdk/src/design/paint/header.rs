//! The top of a page: back, actions, the title and the tabs.

use super::text::{Line, line};
use crate::Rect;
use crate::design::icon::{self, Icon};
use crate::design::{Layout, TextStyle, Tone};
use rd_ui::skin::Brush;

/// A round button in the middle of `area`.
fn circle(brush: &mut Brush, area: Rect, colour: u32, alpha: u8) {
    let side = area.width.min(area.height);
    let at = Rect::new(
        area.x + (area.width - side) / 2,
        area.y + (area.height - side) / 2,
        side,
        side,
    );
    brush.canvas.round(at, side as f32 / 2.0, colour, alpha);
}

impl<M: Clone> Layout<'_, M> {
    pub(super) fn header(&self, brush: &mut Brush) {
        if !self.page.tabs.is_empty() {
            self.glow(brush);
        }
        self.header_buttons(brush);
        self.menu_button(brush);
        self.title(brush);
        self.tab_row(brush);
    }

    /// A glow of the accent behind the header, gone by the time the page begins.
    fn glow(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
        let tall = self.view.y.saturating_sub(units.area.y);
        let step = units.px(4).max(1);
        for y in (0..tall).step_by(step as usize) {
            let strip = Rect::new(
                units.area.x,
                units.area.y + y,
                units.area.width,
                step.min(tall - y),
            );
            let left = u64::from(tall - y);
            let alpha = (48 * left * left / u64::from(tall * tall)) as u8;
            brush.canvas.round(strip, 0.0, theme.accent, alpha);
        }
    }

    /// Back, and the actions: an arrow and words, as Android's top bar has, not filled
    /// buttons.
    fn header_buttons(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
        let side = units.px(22);
        if let Some(back) = self.back {
            let symbol = if self.page.modal {
                circle(brush, back, theme.text, 30);
                Icon::Close
            } else {
                Icon::Previous
            };
            icon::draw(brush.canvas, back, side, symbol, theme.text);
        }
        for (area, action) in self.actions.iter().zip(&self.page.actions) {
            if let Some(symbol) = action.symbol {
                // Filled for the one that finishes a page, grey for any other.
                let ink = if action.tone == Tone::Quiet {
                    circle(brush, *area, theme.text, 30);
                    theme.text
                } else {
                    circle(brush, *area, theme.accent, 255);
                    theme.on_accent
                };
                icon::draw(brush.canvas, *area, side, symbol, ink);
                continue;
            }
            let colour = match action.tone {
                Tone::Usual => theme.accent,
                Tone::Danger => theme.danger,
                Tone::Quiet => theme.text,
            };
            let words = Line {
                text: &action.label,
                style: TextStyle::Action,
                strong: true,
                colour,
                centred: true,
            };
            line(brush, units, *area, words);
        }
    }

    /// The three bars that bring out the side panel.
    fn menu_button(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
        if let Some(menu) = self.menu {
            for line in [-6, 0, 6_i32] {
                let y = (menu.y + menu.height / 2)
                    .saturating_add_signed((line as f32 * units.scale) as i32);
                let bar = Rect::new(menu.x + units.px(11), y, units.px(18), units.px(2));
                brush.canvas.round(bar, units.px(1) as f32, theme.text, 255);
            }
        }
    }

    /// The page's name, between what is at either side of it.
    fn title(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
        let (left, width) = units.column();
        let from = self
            .back
            .or(self.menu)
            .map_or(left + units.px(16), |b| b.x + b.width + units.px(12));
        // Between two circles, whether or not there is a second.
        let to = self
            .actions
            .first()
            .map_or(left + width - units.px(16), |a| a.x - units.px(8));
        let (from, to) = if self.page.modal {
            (left + units.px(96), left + width - units.px(96))
        } else {
            (from, to)
        };
        let title = Rect::new(
            from,
            units.area.y + units.px(28),
            to.saturating_sub(from),
            units.px(40),
        );
        // With tabs and nothing to go back to, the title says where the user is, with the
        // page's name small above it.
        let here = self.page.tabs.get(self.page.tab).map(|tab| &tab.0);
        match here.filter(|_| self.back.is_none()) {
            Some(here) => {
                let above = Rect::new(
                    title.x,
                    units.area.y + units.px(26),
                    title.width,
                    units.px(18),
                );
                let name = Line {
                    text: &self.page.title,
                    style: TextStyle::Caption,
                    strong: true,
                    colour: theme.accent,
                    centred: false,
                };
                line(brush, units, above, name);
                let below = Rect::new(title.x, above.y + above.height, title.width, units.px(34));
                let words = Line {
                    text: here,
                    style: TextStyle::Title,
                    strong: true,
                    colour: theme.text,
                    centred: false,
                };
                line(brush, units, below, words);
            }
            None => {
                let words = Line {
                    text: &self.page.title,
                    style: if self.back.is_some() {
                        TextStyle::Subtitle
                    } else {
                        TextStyle::Title
                    },
                    strong: true,
                    colour: theme.text,
                    centred: self.page.modal,
                };
                line(brush, units, title, words);
            }
        }
    }

    /// The tabs, on one track, when they are not in a panel at the side.
    fn tab_row(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let skin = brush.theme.look.skin();
        let units = self.units;
        // One track holds the tabs, and only the chosen one is filled.
        if !self.page.side
            && let (Some(first), Some(last)) = (self.tabs.first(), self.tabs.last())
        {
            let edge = units.px(4);
            let track = Rect::new(
                first.x - edge,
                first.y - edge,
                last.x + last.width - first.x + edge * 2,
                first.height + edge * 2,
            );
            let round = track.height as f32 / 2.0;
            brush
                .canvas
                .round(track, round, theme.card, theme.card_alpha);
        }
        let across = if self.page.side { &[][..] } else { &self.tabs };
        for (at, (area, (label, _))) in across.iter().zip(&self.page.tabs).enumerate() {
            if at == self.page.tab {
                skin.button(brush, *area, label, Tone::Usual);
            } else {
                let words = Line {
                    text: label,
                    style: TextStyle::Action,
                    strong: true,
                    colour: theme.muted,
                    centred: true,
                };
                line(brush, units, *area, words);
            }
        }
    }
}
