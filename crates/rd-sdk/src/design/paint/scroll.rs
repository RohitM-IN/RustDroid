//! The part of a page that scrolls. Each part is drawn by itself, once, and copied in, cut off
//! where the scrolling ends. Of a long list only what shows is made at all.

use super::block::{FADED, State, block};
use super::item::{art, item};
use super::spinner::spinner;
use super::tile::tile;
use crate::design::cache::Seen;
use crate::design::{Art, Block, Cache, Group, Layout, Paint};
use crate::{Canvas, Rect, Screen};
use rd_ui::skin::Brush;
use std::ops::Range;

impl<M: Clone> Layout<'_, M> {
    pub(super) fn scrolling(
        &self,
        screen: &mut Screen,
        focus: Option<usize>,
        pressed: Option<(usize, usize)>,
        cache: &mut Cache,
    ) {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let units = self.units;
        let view = self.view;
        // A picture of `area`'s size, drawn by `draw`, on the page's background or a card's.
        let own = |area: Rect, carded: bool, draw: &mut dyn FnMut(&mut Brush, Rect)| {
            let mut own = Canvas::new(area.width, area.height);
            let whole = Rect::new(0, 0, area.width, area.height);
            own.fill(whole, theme.bottom);
            if carded {
                own.round(whole, 0.0, theme.card, theme.card_alpha);
            }
            let mut brush = Brush {
                canvas: &mut own,
                fonts,
                theme,
            };
            draw(&mut brush, whole);
            own
        };
        let cell_of = |area, columns, count, at| self.cell_of(area, columns, count, at);
        let sheet_at = self.sheet().map(|(at, _)| at);
        for (at, (area, node)) in self.blocks.iter().zip(&self.nodes).enumerate() {
            let part = &node.block;
            let carded = self.carded[at];
            let y = view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
            // Where it may be seen: within the view, and within the boxes that hold it.
            let (top, below) = self.seen_between(at);
            if y + area.height as i32 <= top as i32 || y >= below as i32 || area.height == 0 {
                continue;
            }
            // How much of the block has scrolled away above.
            let gone = (top as i32 - y).max(0) as u32;
            if sheet_at == Some(at) {
                self.finish(screen, 0..at);
                // The page is dimmed, and the sheet laid over it.
                screen.canvas.round(view, 0.0, 0, 150);
                let shown = Rect::new(area.x, y.max(0) as u32, area.width, area.height);
                let round = units.px(16) as f32;
                screen.canvas.round(shown, round, theme.bottom, 255);
                screen
                    .canvas
                    .round(shown, round, theme.card, theme.card_alpha);
            }
            match part {
                Block::List(rows) => {
                    let (height, gap) = self.row_of(rows.detailed);
                    for row in (gone / (height + gap)) as usize..rows.count {
                        let y = y + (row as u32 * (height + gap)) as i32;
                        if y >= below as i32 {
                            break;
                        }
                        let made = (rows.make)(row);
                        let down = pressed == Some((at, row));
                        let mut seen = Seen::item(&made, (area.width, height), down);
                        seen.carded = carded;
                        let picture = cache.picture(seen, || {
                            let detail: Vec<String> = Some(made.detail.clone())
                                .filter(|d| !d.is_empty())
                                .into_iter()
                                .collect();
                            let whole = Rect::new(0, 0, area.width, height);
                            own(whole, carded, &mut |brush, whole| {
                                let skin = theme.look.skin();
                                item(brush, skin, units, whole, &made, &detail, down);
                            })
                        });
                        screen.canvas.blit(picture, area.x, y, top, below);
                    }
                }
                Block::Tiles(tiles) => {
                    let (wide, high, gap) = self.tile_of(tiles.columns, area.width);
                    let first = (gone / (high + gap) * tiles.columns) as usize;
                    for index in first..tiles.count {
                        let row = index as u32 / tiles.columns;
                        let y = y + (row * (high + gap)) as i32;
                        if y >= below as i32 {
                            break;
                        }
                        let made = (tiles.make)(index);
                        let x = area.x + (index as u32 % tiles.columns) * (wide + gap);
                        let mut seen = Seen::tile(&made, (wide, high));
                        seen.carded = carded;
                        let picture = cache.picture(seen, || {
                            own(Rect::new(0, 0, wide, high), carded, &mut |brush, whole| {
                                tile(brush, units, whole, &made);
                            })
                        });
                        screen.canvas.blit(picture, x, y, top, below);
                    }
                }
                Block::Viewer(viewer) => {
                    let shown = own(*area, carded, &mut |brush, whole| match &viewer.picture {
                        Some(picture) => {
                            picture
                                .0
                                .draw_zoomed(brush.canvas, whole, viewer.zoom, viewer.moved);
                        }
                        None => {
                            let middle = (whole.width / 2, whole.height / 2);
                            art(brush, units, middle, &Art::Folder(theme.muted), "");
                        }
                    });
                    screen.canvas.blit(&shown, area.x, y, top, below);
                }
                // Only what they hold is seen.
                Block::Group {
                    kind:
                        Group::Row
                        | Group::Column
                        | Group::Scroll(_)
                        | Group::Panes { .. }
                        | Group::Sheet,
                    ..
                } => {}
                Block::Spinner => {
                    let turn = self.turn;
                    let shown = own(*area, carded, &mut |brush, whole| {
                        spinner(brush, units, whole, turn);
                    });
                    screen.canvas.blit(&shown, area.x, y, top, below);
                }
                _ => {
                    let focused = focus == Some(at);
                    let pressed = pressed == Some((at, 0));
                    let said = &self.words[at];
                    let caret = self.caret.filter(|_| focused);
                    let picked = self.picked.filter(|_| focused);
                    let lines = match part {
                        Block::Editor { value, .. } => {
                            Some(self.editor_lines(fonts, value, *area, caret))
                        }
                        _ => None,
                    };
                    let draw = || {
                        own(*area, carded, &mut |brush, whole| match part {
                            Block::Drawing(drawing) => (drawing.draw)(Paint {
                                canvas: &mut *brush.canvas,
                                fonts,
                                theme,
                                area: whole,
                                units,
                            }),
                            _ => {
                                let state = State {
                                    said,
                                    focused,
                                    caret,
                                    picked,
                                    lines: lines.as_ref(),
                                    pressed,
                                    chips: &self.chips[at],
                                    pieces: &self.pieces[at],
                                };
                                block(brush, units, whole, part, state, &cell_of);
                            }
                        })
                    };
                    match Seen::of(part, (area.width, area.height), focused, pressed) {
                        Some(mut seen) => {
                            seen.carded = carded;
                            seen.caret = caret;
                            seen.picked = picked;
                            let picture = cache.picture(seen, draw);
                            screen.canvas.blit(picture, area.x, y, top, below);
                        }
                        None => screen.canvas.blit(&draw(), area.x, y, top, below),
                    }
                }
            }
        }
        self.finish(screen, sheet_at.unwrap_or(0)..self.nodes.len());
        self.light(screen, pressed);
    }

    /// What goes over the blocks of `of` once they are drawn.
    fn finish(&self, screen: &mut Screen, of: Range<usize>) {
        self.fade(screen, of.clone());
        for mark in of.filter_map(|at| self.box_mark(at)) {
            let round = mark.width as f32 / 2.0;
            let colour = screen.theme.muted;
            screen.canvas.round(mark, round, colour, 160);
        }
    }

    /// Fades what cannot be used, over what was drawn of it.
    fn fade(&self, screen: &mut Screen, of: Range<usize>) {
        for at in of {
            if !self.nodes[at].style.disabled {
                continue;
            }
            let area = self.blocks[at];
            let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
            let (top, below) = self.seen_between(at);
            let from = y.max(top as i32);
            let to = (y + area.height as i32).min(below as i32);
            if to > from {
                let shown = Rect::new(area.x, from as u32, area.width, (to - from) as u32);
                let under = screen.theme.bottom;
                screen.canvas.round(shown, 0.0, under, FADED);
            }
        }
    }

    /// Lights a group under a finger, over what it holds.
    fn light(&self, screen: &mut Screen, pressed: Option<(usize, usize)>) {
        let Some((at, _)) = pressed else {
            return;
        };
        if !matches!(self.nodes[at].block, Block::Group { .. }) {
            return;
        }
        let area = self.blocks[at];
        let y = self.view.y as i32 + area.y as i32 - self.shift[at] - self.scroll as i32;
        let (top, below) = self.seen_between(at);
        let from = y.max(top as i32) as u32;
        let to = (y + area.height as i32).clamp(from as i32, below.max(from) as i32) as u32;
        let shown = Rect::new(area.x, from, area.width, to - from);
        let round = self.units.px(12) as f32;
        screen.canvas.round(shown, round, screen.theme.text, 28);
    }
}
