//! The cells of a grid.

use crate::Rect;
use crate::design::paint::item::art;
use crate::design::paint::text::{Line, line};
use crate::design::parts::{Cell, Face, Grid};
use crate::design::{Art, TextStyle, Units};
use rd_ui::skin::Brush;

pub(super) fn cells<M>(
    brush: &mut Brush,
    units: Units,
    area: Rect,
    grid: &Grid<M>,
    cell_of: &dyn Fn(Rect, u32, usize, usize) -> Rect,
) {
    for (at, cell) in grid.cells.iter().enumerate() {
        let part = cell_of(area, grid.columns, grid.cells.len(), at);
        one(brush, units, part, cell);
    }
}

fn one<M>(brush: &mut Brush, units: Units, area: Rect, cell: &Cell<M>) {
    let theme = brush.theme;
    let skin = theme.look.skin();
    match &cell.face {
        Face::Blank => {}
        Face::Word => caption(brush, units, area, &cell.label, theme.muted),
        Face::Button(tone) => skin.button(brush, area, &cell.label, *tone),
        Face::Key(accent) => skin.key(brush, area, &cell.label, *accent),
        Face::Chip(picture) => chip(brush, units, area, picture, &cell.label),
    }
}

/// A card with a picture over its name.
fn chip(brush: &mut Brush, units: Units, area: Rect, picture: &Art, label: &str) {
    let theme = brush.theme;
    theme.look.skin().card(brush, area);
    let middle = (area.x + area.width / 2, area.y + area.height * 2 / 5);
    art(brush, units, middle, picture, label);
    let top = area.y + area.height.saturating_sub(units.px(28));
    let under = Rect::new(area.x, top, area.width, units.px(24));
    caption(brush, units, under, label, theme.text);
}

fn caption(brush: &mut Brush, units: Units, area: Rect, text: &str, colour: u32) {
    let words = Line {
        text,
        style: TextStyle::Caption,
        strong: true,
        colour,
        centred: true,
    };
    line(brush, units, area, words);
}
