//! The bottom bar, the scroll mark, the floating button and the passing word.

use super::text::{Line, line};
use crate::Rect;
use crate::design::{Block, Layout, TextStyle, Tone};
use rd_ui::skin::Brush;

impl<M: Clone> Layout<'_, M> {
    pub(super) fn foot(&self, brush: &mut Brush) {
        self.bottom_bar(brush);
        self.badges(brush);
        self.scroll_mark(brush);
        self.floating_button(brush);
        self.tooltip(brush);
        self.passing_word(brush);
    }

    /// The places or tools of the bar at the bottom.
    fn bottom_bar(&self, brush: &mut Brush) {
        let skin = brush.theme.look.skin();
        for (at, (area, action)) in self.bar.iter().zip(&self.page.bar).enumerate() {
            let on = self.page.chosen == Some(at);
            let tone = if on { Tone::Usual } else { action.tone };
            skin.button(brush, *area, &action.label, tone);
        }
    }

    /// How many new things wait at places of the bar.
    fn badges(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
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
            line(brush, units, mark, words);
        }
    }

    /// Where in the page this is, when not all of it shows.
    fn scroll_mark(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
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
    }

    /// The button afloat over the page.
    fn floating_button(&self, brush: &mut Brush) {
        let skin = brush.theme.look.skin();
        let units = self.units;
        if let (Some(area), Some((label, _))) = (self.floating, &self.page.floating) {
            brush
                .canvas
                .shadow(area, area.height as f32 / 2.0, units.px(12), 110);
            skin.button(brush, area, label, Tone::Usual);
        }
    }

    /// The name of what a finger rests on, over it.
    fn tooltip(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let skin = brush.theme.look.skin();
        let units = self.units;
        let named = self.tip.and_then(|at| {
            let said = match &self.nodes.get(at)?.block {
                Block::Icon { name, .. } => name.as_str(),
                _ => self.tip_of(at)?,
            };
            Some((at, said))
        });
        if let Some((at, name)) = named {
            let area = self.blocks[at];
            let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
            let size = units.text(skin.design().size(TextStyle::Caption));
            let wide = brush.fonts.regular.width(name, size) + units.px(24);
            let x = (area.x + area.width / 2)
                .saturating_sub(wide / 2)
                .min((units.area.x + units.area.width).saturating_sub(wide));
            let top = (y - units.px(36) as i32).max(units.area.y as i32) as u32;
            let pill = Rect::new(x, top, wide, units.px(32));
            let round = units.px(16) as f32;
            brush.canvas.round(pill, round, theme.text, 235);
            let words = Line {
                text: name,
                style: TextStyle::Caption,
                strong: false,
                colour: theme.bottom,
                centred: true,
            };
            line(brush, units, pill, words);
        }
    }

    /// The toast or snackbar.
    fn passing_word(&self, brush: &mut Brush) {
        let theme = brush.theme;
        let units = self.units;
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
            line(brush, units, room, words);
            if let (Some(area), Some((label, _))) = (self.offer, &self.page.offer) {
                let words = Line {
                    text: label,
                    style: TextStyle::Action,
                    strong: true,
                    colour: theme.accent,
                    centred: true,
                };
                line(brush, units, area, words);
            }
        }
    }
}
