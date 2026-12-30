//! Blocks already drawn, so that scrolling only copies them.

use super::parts::{Face, Shows};
use super::{Accessory, Art, Block, Item, Layout, Tile};
use crate::{Canvas, Theme};
use std::collections::HashMap;

/// Screens' worth of pixels kept drawn.
const SCREENS: u64 = 4;

/// Everything about a part that its picture is drawn from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Seen {
    kind: u8,
    words: Vec<String>,
    /// An accessory, a tone, how far done or a drawing's key.
    state: u64,
    art: Option<Art>,
    faces: Vec<Face>,
    shows: Option<Shows>,
    pressed: bool,
    focused: bool,
    /// Where the cursor is, if it was put somewhere.
    pub(super) caret: Option<usize>,
    pub(super) picked: Option<(usize, usize)>,
    /// Drawn on a card rather than on the page.
    pub(super) carded: bool,
    pub(super) size: (u32, u32),
}

impl Seen {
    fn new(kind: u8, size: (u32, u32)) -> Self {
        Self {
            kind,
            words: Vec::new(),
            state: 0,
            art: None,
            faces: Vec::new(),
            shows: None,
            pressed: false,
            focused: false,
            caret: None,
            picked: None,
            carded: false,
            size,
        }
    }

    pub(super) fn item<M>(item: &Item<M>, size: (u32, u32), pressed: bool) -> Self {
        let accessory = match item.accessory {
            Accessory::None => 0,
            Accessory::Switch(on) => 1 + u64::from(on),
            Accessory::Check(on) => 3 + u64::from(on),
            Accessory::Radio(on) => 5 + u64::from(on),
        };
        let selected = item.selected.map_or(0, |on| 1 + u64::from(on));
        let progress = item.progress.map_or(0, |done| 1 + u64::from(done));
        Self {
            words: vec![item.title.clone(), item.detail.clone()],
            state: accessory
                + 16 * selected
                + 64 * u64::from(item.enabled)
                + 128 * u64::from(item.movable.is_some())
                + 256 * progress,
            art: item.art.clone(),
            pressed,
            ..Self::new(0, size)
        }
    }

    pub(super) fn tile<M>(tile: &Tile<M>, size: (u32, u32)) -> Self {
        Self {
            words: vec![tile.title.clone(), tile.detail.clone()],
            state: tile.selected.map_or(0, |on| 1 + u64::from(on)),
            shows: Some(tile.shows.clone()),
            ..Self::new(1, size)
        }
    }

    /// `None` for what is drawn every time.
    pub(super) fn of<M>(
        block: &Block<M>,
        size: (u32, u32),
        focused: bool,
        pressed: bool,
    ) -> Option<Self> {
        let words = |kind, words: Vec<&String>, state| Self {
            words: words.into_iter().cloned().collect(),
            state,
            focused,
            pressed,
            ..Self::new(kind, size)
        };
        Some(match block {
            Block::Item(item) => Self::item(item, size, pressed),
            Block::Label(label) => words(
                2,
                vec![&label.text],
                (label.style as u64) << 32
                    | u64::from(label.step.unwrap_or(0)) << 16
                    | u64::from(label.inset) << 1
                    | u64::from(label.muted),
            ),
            Block::Button { label, tone, .. } => words(5, vec![label], *tone as u64),
            // Which are on is told apart by a mark before each name.
            Block::Chips(chips) => Self {
                words: chips
                    .iter()
                    .map(|c| format!("{}{}", u8::from(c.on), c.label))
                    .collect(),
                ..words(19, Vec::new(), 0)
            },
            Block::Divider => words(20, Vec::new(), 0),
            Block::Icon { icon, .. } => words(22, Vec::new(), *icon as u64),
            // A mark before each tells its style.
            // A paragraph with pictures is drawn each time.
            Block::Rich(pieces) if pieces.iter().any(|p| p.picture.is_some()) => return None,
            Block::Rich(pieces) => Self {
                words: pieces
                    .iter()
                    .map(|p| {
                        let style = u8::from(p.strong)
                            + 2 * u8::from(p.muted)
                            + 4 * u8::from(p.tap.is_some());
                        format!("{style}{}", p.text)
                    })
                    .collect(),
                ..words(23, Vec::new(), 0)
            },
            Block::Group { .. } => words(21, Vec::new(), 0),
            Block::Input {
                value,
                hint,
                secret,
                ..
            } => words(6, vec![value, hint], u64::from(*secret)),
            Block::Editor { value, .. } => words(7, vec![value], 0),
            Block::Progress(done) => words(8, Vec::new(), u64::from(*done)),
            Block::Empty { title, hint } => words(9, vec![title, hint], 0),
            Block::Gap | Block::Space(_) => words(10, Vec::new(), 0),
            Block::Grid(grid) => {
                let labels = grid.cells.iter().map(|c| &c.label).collect();
                Self {
                    faces: grid.cells.iter().map(|c| c.face.clone()).collect(),
                    ..words(12, labels, u64::from(grid.columns))
                }
            }
            Block::Slider { done, .. } => words(13, Vec::new(), u64::from(*done)),
            Block::Segmented { chosen, options } => {
                words(14, options.iter().map(|o| &o.0).collect(), *chosen as u64)
            }
            Block::Stepper { title, value, .. } => words(15, vec![title, value], 0),
            Block::Crumbs(parts) => words(16, parts.iter().map(|p| &p.0).collect(), 0),
            Block::Picture { picture, .. } => Self {
                shows: Some(Shows::Image(picture.clone())),
                ..words(17, Vec::new(), 0)
            },
            Block::Drawing(drawing) => words(18, Vec::new(), drawing.key?),
            // Changes or moves too often to be worth keeping, as a stopwatch's figures do, or is
            // made of parts that are kept one by one.
            Block::Figures { .. }
            | Block::Spinner
            | Block::Viewer(_)
            | Block::List(_)
            | Block::Tiles(_) => {
                return None;
            }
        })
    }
}

/// Keep one for each screen being drawn, and give it to [`Layout::draw`].
#[derive(Default)]
pub struct Cache {
    /// What the pictures were drawn under.
    under: Option<(Theme, u32)>,
    blocks: HashMap<Seen, Canvas>,
    pixels: u64,
}

impl Cache {
    /// Forgets the pictures if they would look different now, or there are too many.
    pub(super) fn ready<M>(&mut self, theme: Theme, layout: &Layout<'_, M>) {
        let under = (theme, layout.units.scale.to_bits());
        let area = layout.units.area;
        let most = u64::from(area.width) * u64::from(area.height) * SCREENS;
        if self.under != Some(under) || self.pixels > most {
            self.under = Some(under);
            self.blocks.clear();
            self.pixels = 0;
        }
    }

    pub(super) fn picture(&mut self, seen: Seen, draw: impl FnOnce() -> Canvas) -> &Canvas {
        let pixels = &mut self.pixels;
        self.blocks.entry(seen).or_insert_with_key(|seen| {
            *pixels += u64::from(seen.size.0) * u64::from(seen.size.1);
            draw()
        })
    }
}
