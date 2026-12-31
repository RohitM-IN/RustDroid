//! What a finger works: buttons, symbols, chips and the slider.

use crate::Rect;
use crate::design::icon;
use crate::design::{Chip, Icon, Tone, Units};
use rd_ui::skin::Brush;

pub(super) fn button(brush: &mut Brush, area: Rect, label: &str, tone: Tone, pressed: bool) {
    let skin = brush.theme.look.skin();
    skin.button(brush, area, label, tone);
    if pressed {
        skin.pressed(brush, area);
    }
}

pub(super) fn icon(brush: &mut Brush, units: Units, area: Rect, icon: Icon, pressed: bool) {
    let colour = brush.theme.text;
    if pressed {
        let round = area.height as f32 / 2.0;
        brush.canvas.round(area, round, colour, 28);
    }
    icon::draw(brush.canvas, area, units.px(24), icon, colour);
}

/// Each chip where the layout put it, `places` being from the block's corner.
pub(super) fn chips<M>(brush: &mut Brush, area: Rect, chips: &[Chip<M>], places: &[Rect]) {
    let skin = brush.theme.look.skin();
    for (chip, at) in chips.iter().zip(places) {
        let part = Rect::new(area.x + at.x, area.y + at.y, at.width, at.height);
        let tone = if chip.on { Tone::Usual } else { Tone::Quiet };
        skin.button(brush, part, &chip.label, tone);
    }
}

pub(super) fn slider(brush: &mut Brush, units: Units, area: Rect, done: u32) {
    let theme = brush.theme;
    // In from the ends by the knob, which would else be cut off.
    let inset = units.px(crate::design::layout::SLIDER_INSET);
    let width = area.width.saturating_sub(inset * 2);
    let track = Rect::new(area.x + inset, area.y + units.px(17), width, units.px(6));
    theme
        .look
        .skin()
        .bar(brush, track, done, theme.accent, units.px(12));
}
