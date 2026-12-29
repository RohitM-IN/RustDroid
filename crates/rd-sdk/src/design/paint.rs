//! What a page looks like. Every control is painted by the theme's look.

use super::cache::Seen;
use super::{Accessory, Art, Block, Cache, Item, Layout, TextStyle, Tone, Units};
use crate::{Canvas, Font, Rect, Screen, wrap};
use rd_ui::skin::{Brush, Skin};

fn cut(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), size) > width {}
    format!("{cut}…")
}

/// One piece of text in `area`: from its left or in its middle, halfway down.
struct Line<'a> {
    text: &'a str,
    style: TextStyle,
    strong: bool,
    colour: u32,
    centred: bool,
}

fn line(brush: &mut Brush, units: Units, area: Rect, line: Line) {
    let font = if line.strong {
        &brush.fonts.semibold
    } else {
        &brush.fonts.regular
    };
    let skin = brush.theme.look.skin();
    let size = units.text(skin.design().size(line.style));
    let text = cut(font, line.text, size, area.width);
    let spare = area.width.saturating_sub(font.width(&text, size));
    let x = area.x + if line.centred { spare / 2 } else { 0 };
    let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
    brush.canvas.text(font, &text, x, y, size, line.colour);
}

fn art(brush: &mut Brush, units: Units, (x, y): (u32, u32), art: Art, name: &str) {
    let theme = brush.theme;
    let radius = units.px(16);
    match art {
        Art::Symbol(glyph, colour) => {
            let style = theme.icon_style(colour);
            if let Some(border) = style.border {
                brush.canvas.circle(x, y, radius, border);
                brush.canvas.circle(x, y, radius - 2, style.tile);
            } else {
                brush.canvas.circle(x, y, radius, style.tile);
            }
            brush
                .canvas
                .glyph(glyph, (x, y), radius * 2, style.ink, style.tile);
        }
        Art::App(app) => {
            let area = Rect::new(x - radius, y - radius, radius * 2, radius * 2);
            brush.canvas.app_icon(brush.fonts, &theme, app, name, area);
        }
    }
}

fn item<M>(
    brush: &mut Brush,
    skin: &dyn Skin,
    units: Units,
    area: Rect,
    item: &Item<M>,
    pressed: bool,
) {
    let theme = brush.theme;
    let px = |u| units.px(u);
    skin.card(brush, area);
    if pressed {
        skin.pressed(brush, area);
    }
    // The words and what goes with them sit in the first 56 units; a bar goes under.
    let middle = area.y + px(28);
    let mut x = area.x + px(16);
    if let Some(picture) = item.art {
        art(
            brush,
            units,
            (area.x + px(28), middle),
            picture,
            &item.title,
        );
        x = area.x + px(56);
    }
    let taken = match item.accessory {
        Accessory::None => px(16),
        _ => px(76),
    };
    let room = (area.x + area.width).saturating_sub(x + taken);
    let title = Line {
        text: &item.title,
        style: TextStyle::Body,
        strong: false,
        colour: theme.text,
        centred: false,
    };
    if item.detail.is_empty() {
        line(brush, units, Rect::new(x, area.y, room, px(56)), title);
    } else {
        line(
            brush,
            units,
            Rect::new(x, area.y + px(6), room, px(26)),
            title,
        );
        let detail = Line {
            text: &item.detail,
            style: TextStyle::Caption,
            strong: false,
            colour: theme.muted,
            centred: false,
        };
        line(
            brush,
            units,
            Rect::new(x, area.y + px(31), room, px(20)),
            detail,
        );
    }
    let end = area.x + area.width - px(16);
    match item.accessory {
        Accessory::None => {}
        Accessory::Switch(on) => {
            let track = Rect::new(end - px(48), middle - px(14), px(48), px(28));
            skin.switch(brush, track, on);
        }
        Accessory::Check(on) => {
            let square = Rect::new(end - px(24), middle - px(12), px(24), px(24));
            skin.checkbox(brush, square, on);
        }
        Accessory::Radio(on) => {
            let square = Rect::new(end - px(22), middle - px(11), px(22), px(22));
            skin.radio(brush, square, on);
        }
    }
    if let Some(done) = item.progress {
        let track = Rect::new(
            area.x + px(16),
            area.y + px(56),
            area.width.saturating_sub(px(32)),
            px(7),
        );
        skin.bar(brush, track, done, theme.accent, 0);
    }
}

/// Draws one block into `area` of whatever `brush` paints on.
fn block<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    part: &Block<M>,
    focused: bool,
    pressed: bool,
) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    let px = |u| units.px(u);
    let quiet = |text, style, centred| Line {
        text,
        style,
        strong: false,
        colour: theme.muted,
        centred,
    };
    match part {
        Block::Header(text) | Block::Note(text) => {
            line(brush, units, area, quiet(text, TextStyle::Caption, false));
        }
        Block::Item(row) => item(brush, skin, units, area, row, pressed),
        Block::Gap => {}
        Block::Button { label, tone, .. } => {
            skin.button(brush, area, label, *tone);
            if pressed {
                skin.pressed(brush, area);
            }
        }
        Block::Input { value, hint, .. } => {
            skin.field(brush, area, value, hint, focused);
        }
        Block::Editor { value, .. } => {
            skin.card(brush, area);
            let font = &brush.fonts.regular;
            let size = units.text(skin.design().body);
            let step = px(24);
            let lines = wrap(value, area.width.saturating_sub(px(32)), |l| {
                font.width(l, size)
            });
            // The end, where the typing is.
            let room = (area.height.saturating_sub(px(24)) / step).max(1) as usize;
            let shown = &lines[lines.len().saturating_sub(room)..];
            let (x, top) = (area.x + px(16), area.y + px(12));
            for (y, text) in (top..).step_by(step as usize).zip(shown) {
                brush.canvas.text(font, text, x, y, size, theme.text);
            }
            if focused {
                let last = shown.last().map_or("", String::as_str);
                let y = top + (shown.len() as u32).saturating_sub(1) * step;
                let after = x + font.width(last, size) + 2;
                skin.cursor(brush, after, y);
            }
        }
        Block::Progress(done) => skin.bar(brush, area, *done, theme.accent, 0),
        Block::Empty { title, hint } => {
            let middle = area.y + area.height / 3;
            let top = Rect::new(area.x, middle, area.width, px(32));
            line(brush, units, top, quiet(title, TextStyle::Subtitle, true));
            let under = Rect::new(area.x, middle + px(36), area.width, px(24));
            line(brush, units, under, quiet(hint, TextStyle::Caption, true));
        }
    }
}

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
            let picture = cache.picture(seen, || {
                let mut own = Canvas::new(area.width, area.height);
                let whole = Rect::new(0, 0, area.width, area.height);
                own.fill(whole, theme.bottom);
                let mut brush = Brush {
                    canvas: &mut own,
                    fonts,
                    theme,
                };
                block(&mut brush, units, whole, part, focused, pressed);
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

        let (Some(dialog), Some([panel, cancel, confirm])) = (&self.page.dialog, self.dialog)
        else {
            return;
        };
        skin.dim(&mut brush, panel);
        skin.panel(&mut brush, panel);
        let inside = |top, height| {
            Rect::new(
                panel.x + units.px(20),
                panel.y + units.px(top),
                panel.width.saturating_sub(units.px(40)),
                units.px(height),
            )
        };
        let name = Line {
            text: &dialog.title,
            style: TextStyle::Heading,
            strong: true,
            colour: theme.text,
            centred: false,
        };
        line(&mut brush, units, inside(16, 32), name);
        let text = Line {
            text: &dialog.text,
            style: TextStyle::Detail,
            strong: false,
            colour: theme.muted,
            centred: false,
        };
        line(&mut brush, units, inside(60, 28), text);
        skin.button(&mut brush, cancel, &dialog.cancel.0, Tone::Quiet);
        skin.button(&mut brush, confirm, &dialog.confirm.0, dialog.confirm.2);
    }
}
