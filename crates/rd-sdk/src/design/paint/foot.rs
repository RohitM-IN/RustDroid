//! The bottom bar, the scroll mark, the floating button and the passing word.

use super::text::{Line, line};
use crate::design::icon;
use crate::design::{Block, Layout, Paint, TextStyle, Tone};
use crate::{Canvas, Rect};
use rd_ui::skin::Brush;

impl<M: Clone> Layout<'_, M> {
    pub(super) fn foot(&self, brush: &mut Brush) {
        self.docked(brush);
        self.bottom_bar(brush);
        self.round_buttons(brush);
        self.badges(brush);
        self.scroll_mark(brush);
        self.floating_button(brush);
        self.tooltip(brush);
        self.passing_word(brush);
    }

    /// The strip above the bar, drawn each time.
    fn docked(&self, brush: &mut Brush) {
        let (Some(area), Some(dock)) = (self.dock, &self.page.dock) else {
            return;
        };
        let theme = brush.theme;
        let whole = Rect::new(0, 0, area.width, area.height);
        let mut shown = Canvas::new(area.width, area.height);
        shown.fill(whole, theme.bottom);
        (dock.draw)(Paint {
            canvas: &mut shown,
            fonts: brush.fonts,
            theme,
            area: whole,
            units: self.units,
        });
        let end = area.y + area.height;
        brush
            .canvas
            .blit(&shown, area.x, area.y as i32, area.y, end);
    }

    /// The places of the bar at the bottom, the chosen one on a pill, or its tools as
    /// buttons.
    fn bottom_bar(&self, brush: &mut Brush) {
        let skin = brush.theme.look.skin();
        let theme = brush.theme;
        let units = self.units;
        let symbols = &self.page.symbols;
        // One pill holds the places that have symbols.
        if !symbols.is_empty()
            && let (Some(first), Some(last)) = (self.bar.first(), self.bar.last())
        {
            let edge = units.px(4);
            let track = Rect::new(
                first.x - edge,
                first.y - edge,
                last.x + last.width - first.x + edge * 2,
                first.height + edge * 2,
            );
            let round = track.height as f32 / 2.0;
            let shade = if theme.is_light() { 50 } else { 90 };
            brush.canvas.shadow(track, round, units.px(12), shade);
            // A tint of the text colour lifts the pill off a dark page; on a light one it is mud.
            if theme.is_light() {
                brush.canvas.round(track, round, theme.card, 255);
            } else {
                brush.canvas.round(track, round, theme.text, 46);
            }
        }
        for (at, (area, action)) in self.bar.iter().zip(&self.page.bar).enumerate() {
            let Some(chosen) = self.page.chosen else {
                skin.button(brush, *area, &action.label, action.tone);
                continue;
            };
            let on = chosen == at;
            let symbol = symbols.get(at);
            if on {
                let wide = units.px(104).min(area.width);
                let tall = if symbol.is_some() {
                    area.height
                } else {
                    units.px(40)
                };
                let pill = Rect::new(
                    area.x + (area.width - wide) / 2,
                    area.y + area.height.saturating_sub(tall) / 2,
                    wide,
                    tall,
                );
                let (colour, alpha) = if theme.is_light() {
                    (theme.text, 20)
                } else {
                    (theme.bottom, 190)
                };
                brush.canvas.round(pill, tall as f32 / 2.0, colour, alpha);
            }
            let colour = if on { theme.accent } else { theme.text };
            let mut name = *area;
            if let Some(&symbol) = symbol {
                let side = units.px(26);
                let top = Rect::new(area.x, area.y + units.px(10), area.width, side);
                icon::draw(brush.canvas, top, side, symbol, colour);
                name = Rect::new(area.x, area.y + units.px(40), area.width, units.px(20));
            }
            let words = Line {
                text: &action.label,
                style: if symbol.is_some() {
                    TextStyle::Caption
                } else {
                    TextStyle::Action
                },
                strong: on,
                colour,
                centred: true,
            };
            line(brush, units, name, words);
        }
    }

    /// The round buttons, the larger one in the accent with its glow.
    fn round_buttons(&self, brush: &mut Brush) {
        let theme = brush.theme;
        for (area, &(symbol, _, tone)) in self.rounds.iter().zip(&self.page.rounds) {
            let round = area.height as f32 / 2.0;
            let ink = if tone == Tone::Usual {
                let centre = (
                    (area.x + area.width / 2) as i32,
                    (area.y + area.height / 2) as i32,
                );
                brush.canvas.glow(centre, area.width, theme.accent, 70);
                brush.canvas.round(*area, round, theme.accent, 255);
                let rim = self.units.px(1).max(1);
                let within = Rect::new(
                    area.x + rim,
                    area.y + rim,
                    area.width - rim * 2,
                    area.height - rim * 2,
                );
                // Shades the middle, leaving the rim bright. A light shade would fade it.
                if !theme.is_light() {
                    brush
                        .canvas
                        .round(within, within.height as f32 / 2.0, theme.bottom, 96);
                }
                theme.on_accent
            } else {
                brush
                    .canvas
                    .round(*area, round, theme.card, theme.card_alpha);
                theme.text
            };
            icon::draw(brush.canvas, *area, area.width * 2 / 5, symbol, ink);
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
