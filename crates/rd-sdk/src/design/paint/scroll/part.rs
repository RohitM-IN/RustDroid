//! One part: a picture being looked at, a spinner, or any other, which is kept while it looks
//! the same.

use super::{Held, Placed, picture_of};
use crate::Screen;
use crate::design::cache::Seen;
use crate::design::paint::block::{State, block};
use crate::design::paint::item::art;
use crate::design::paint::spinner::spinner;
use crate::design::parts::Viewer;
use crate::design::{Art, Block, Cache, Layout, Paint};

impl<M: Clone> Layout<'_, M> {
    pub(super) fn viewing(&self, screen: &mut Screen, placed: Placed, viewer: &Viewer<M>) {
        let units = self.units;
        let shown = picture_of(
            screen,
            placed.area,
            placed.carded,
            |brush, whole| match &viewer.picture {
                Some(picture) => {
                    picture
                        .0
                        .draw_zoomed(brush.canvas, whole, viewer.zoom, viewer.moved);
                }
                None => {
                    let middle = (whole.width / 2, whole.height / 2);
                    let folder = Art::Folder(brush.theme.muted);
                    art(brush, units, middle, &folder, "");
                }
            },
        );
        screen
            .canvas
            .blit(&shown, placed.area.x, placed.y, placed.top, placed.below);
    }

    /// Drawn each frame, as it turns.
    pub(super) fn spinning(&self, screen: &mut Screen, placed: Placed) {
        let (units, turn) = (self.units, self.turn);
        let shown = picture_of(screen, placed.area, placed.carded, |brush, whole| {
            spinner(brush, units, whole, turn);
        });
        screen
            .canvas
            .blit(&shown, placed.area.x, placed.y, placed.top, placed.below);
    }

    pub(super) fn still(
        &self,
        screen: &mut Screen,
        placed: Placed,
        part: &Block<M>,
        held: Held,
        cache: &mut Cache,
    ) {
        let (at, area) = (placed.at, placed.area);
        let focused = held.focus == Some(at);
        let pressed = held.pressed == Some((at, 0));
        let caret = self.caret.filter(|_| focused);
        let picked = self.picked.filter(|_| focused);
        let lines = match part {
            Block::Editor { value, .. } => {
                Some(self.editor_lines(screen.fonts, value, area, caret))
            }
            _ => None,
        };
        let state = State {
            said: &self.words[at],
            focused,
            caret,
            picked,
            lines: lines.as_ref(),
            pressed,
            carded: placed.carded,
            chips: &self.chips[at],
            pieces: &self.pieces[at],
        };
        let units = self.units;
        let draw = |screen: &Screen| {
            picture_of(screen, area, placed.carded, |brush, whole| match part {
                Block::Drawing(drawing) => (drawing.draw)(Paint {
                    canvas: &mut *brush.canvas,
                    fonts: brush.fonts,
                    theme: brush.theme,
                    area: whole,
                    units,
                }),
                _ => {
                    let cell_of = |area, columns, count, at| self.cell_of(area, columns, count, at);
                    block(brush, units, whole, part, state, &cell_of);
                }
            })
        };
        match Seen::of(part, (area.width, area.height), focused, pressed) {
            Some(mut seen) => {
                seen.carded = placed.carded;
                seen.caret = caret;
                seen.picked = picked;
                let picture = cache.picture(seen, || draw(screen));
                screen
                    .canvas
                    .blit(picture, area.x, placed.y, placed.top, placed.below);
            }
            None => {
                let shown = draw(screen);
                screen
                    .canvas
                    .blit(&shown, area.x, placed.y, placed.top, placed.below);
            }
        }
    }
}
