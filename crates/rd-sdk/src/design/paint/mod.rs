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
use crate::Screen;
use crate::design::Cache;
use crate::design::DIALOG;
use crate::design::Layout;
use crate::design::TextStyle;
use crate::design::Tone;
use crate::{Canvas, Rect};
use rd_ui::skin::Brush;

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
        let skin = theme.look.skin();
        let tabbed = !self.page.tabs.is_empty();
        if tabbed {
            // A glow of the accent behind the header, gone by the time the page begins.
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
        if let Some(back) = self.back {
            skin.button(&mut brush, back, "Back", Tone::Quiet);
        }
        for (area, action) in self.actions.iter().zip(&self.page.actions) {
            skin.button(&mut brush, *area, &action.label, action.tone);
        }
        let (left, width) = units.column();
        let from = self
            .back
            .or(self.menu)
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
        if let Some(menu) = self.menu {
            for line in [-6, 0, 6_i32] {
                let y = (menu.y + menu.height / 2)
                    .saturating_add_signed((line as f32 * units.scale) as i32);
                let bar = Rect::new(menu.x + units.px(11), y, units.px(18), units.px(2));
                brush.canvas.round(bar, units.px(1) as f32, theme.text, 255);
            }
        }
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
                line(&mut brush, units, above, name);
                let below = Rect::new(title.x, above.y + above.height, title.width, units.px(34));
                let words = Line {
                    text: here,
                    style: TextStyle::Title,
                    strong: true,
                    colour: theme.text,
                    centred: false,
                };
                line(&mut brush, units, below, words);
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
                    centred: false,
                };
                line(&mut brush, units, title, words);
            }
        }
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
                skin.button(&mut brush, *area, label, Tone::Usual);
            } else {
                let words = Line {
                    text: label,
                    style: TextStyle::Action,
                    strong: true,
                    colour: theme.muted,
                    centred: true,
                };
                line(&mut brush, units, *area, words);
            }
        }

        for (at, (area, action)) in self.bar.iter().zip(&self.page.bar).enumerate() {
            let on = self.page.chosen == Some(at);
            let tone = if on { Tone::Usual } else { action.tone };
            skin.button(&mut brush, *area, &action.label, tone);
        }
        for &(place, count) in &self.page.badges {
            let Some(area) = self.bar.get(place) else {
                continue;
            };
            let text = if count > 99 {
                "99+".into()
            } else {
                count.to_string()
            };
            let mark = Rect::new(
                (area.x + area.width).saturating_sub(units.px(32)),
                area.y,
                units.px(28),
                units.px(20),
            );
            brush
                .canvas
                .round(mark, units.px(10) as f32, theme.danger, 255);
            let words = Line {
                text: &text,
                style: TextStyle::Caption,
                strong: true,
                colour: theme.on_danger,
                centred: true,
            };
            line(&mut brush, units, mark, words);
        }
        // Where in the page this is, when not all of it shows.
        if self.most() > 0 && self.view.height > 0 {
            let (view, all) = (self.view.height, self.view.height + self.most());
            let long = (view * view / all).max(units.px(24)).min(view);
            let down = (view - long) * self.scroll / self.most();
            let thumb = Rect::new(
                (units.area.x + units.area.width).saturating_sub(units.px(5)),
                self.view.y + down,
                units.px(3),
                long,
            );
            brush
                .canvas
                .round(thumb, units.px(2) as f32, theme.muted, 140);
        }
        if let (Some(area), Some((label, _))) = (self.floating, &self.page.floating) {
            brush
                .canvas
                .shadow(area, area.height as f32 / 2.0, units.px(12), 110);
            skin.button(&mut brush, area, label, Tone::Usual);
        }
        if let Some(pill) = self.toast {
            let round = units.px(18) as f32;
            brush.canvas.round(pill, round, theme.text, 235);
            let taken = self.offer.map_or(0, |offer| offer.width);
            let room = Rect::new(
                pill.x + units.px(16),
                pill.y,
                pill.width.saturating_sub(taken + units.px(32)),
                pill.height,
            );
            let words = Line {
                text: &self.page.toast,
                style: TextStyle::Caption,
                strong: false,
                colour: theme.bottom,
                centred: taken == 0,
            };
            line(&mut brush, units, room, words);
            if let (Some(area), Some((label, _))) = (self.offer, &self.page.offer) {
                let words = Line {
                    text: label,
                    style: TextStyle::Action,
                    strong: true,
                    colour: theme.accent,
                    centred: true,
                };
                line(&mut brush, units, area, words);
            }
        }
        self.draw_menu(screen);
        self.draw_dialog(screen, focus == Some(DIALOG));
    }

    /// The side panel, over the page, which it dims.
    fn draw_menu(&self, screen: &mut Screen) {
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

    /// Draws only the question, over what is on the screen already.
    pub(crate) fn draw_dialog(&self, screen: &mut Screen, typing: bool) {
        if let (Some(question), Some(at)) = (&self.page.dialog, &self.dialog) {
            dialog(&mut screen.brush(), self.units, question, at, typing);
        }
    }
}
