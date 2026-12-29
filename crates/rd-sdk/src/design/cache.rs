//! Blocks already drawn, so that scrolling only copies them.

use super::{Accessory, Art, Block, Layout};
use crate::{Canvas, Theme};
use std::collections::HashMap;

/// Screens' worth of pixels kept drawn.
const SCREENS: u64 = 4;

/// Everything about a block that its picture is drawn from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Seen {
    pub(super) kind: u8,
    pub(super) words: [String; 2],
    /// An accessory, a tone or how far done.
    pub(super) state: u32,
    pub(super) art: Option<Art>,
    pub(super) progress: Option<u32>,
    pub(super) pressed: bool,
    pub(super) size: (u32, u32),
    pub(super) focused: bool,
}

impl Seen {
    pub(super) fn of<M>(block: &Block<M>, size: (u32, u32), focused: bool, pressed: bool) -> Self {
        let (art, progress) = match block {
            Block::Item(item) => (item.art, item.progress),
            _ => (None, None),
        };
        let none = String::new;
        let (kind, words, state) = match block {
            Block::Header(text) => (0, [text.clone(), none()], 0),
            Block::Note(text) => (1, [text.clone(), none()], 0),
            Block::Item(item) => {
                let words = [item.title.clone(), item.detail.clone()];
                let accessory = match item.accessory {
                    Accessory::None => 0,
                    Accessory::Switch(on) => 1 + u32::from(on),
                    Accessory::Check(on) => 3 + u32::from(on),
                    Accessory::Radio(on) => 5 + u32::from(on),
                };
                (2, words, accessory)
            }
            Block::Button { label, tone, .. } => (3, [label.clone(), none()], *tone as u32),
            Block::Input { value, hint, .. } => (4, [value.clone(), hint.clone()], 0),
            Block::Editor { value, .. } => (5, [value.clone(), none()], 0),
            Block::Progress(done) => (6, [none(), none()], *done),
            Block::Empty { title, hint } => (7, [title.clone(), hint.clone()], 0),
            Block::Gap => (8, [none(), none()], 0),
            Block::Text(text) => (9, [text.clone(), none()], 0),
        };
        Self {
            kind,
            words,
            state,
            size,
            focused,
            art,
            progress,
            pressed,
        }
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
