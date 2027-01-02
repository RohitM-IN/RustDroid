//! What a touch on a laid out page means.

use super::{DIALOG, Hit, Layout};
use crate::Rect;
use crate::design::{Block, Gesture, Point};

impl<M: Clone> Layout<'_, M> {
    /// The block under a point of the screen, and the point from its top left corner.
    pub(super) fn block_at(&self, x: i32, y: i32) -> Option<(usize, i32, i32)> {
        if !self.view.contains(x, y) {
            return None;
        }
        let y = y - self.view.y as i32 + self.scroll as i32;
        // The innermost comes last.
        let at = (0..self.blocks.len()).rev().find(|&at| {
            let (area, (top, end)) = (self.blocks[at], self.clips[at]);
            (top..end).contains(&y) && area.contains(x, y + self.shift[at])
        })?;
        // While a sheet is up, only what is in it is touched.
        if let Some((sheet, _)) = self.sheet()
            && self.rising(at, |of| (of == sheet).then_some(())).is_none()
        {
            return None;
        }
        if self.disabled(at) {
            return None;
        }
        let area = self.blocks[at];
        Some((at, x - area.x as i32, y + self.shift[at] - area.y as i32))
    }

    /// Whether the node, or one holding it, cannot be used now.
    fn disabled(&self, at: usize) -> bool {
        self.rising(at, |of| self.nodes[of].style.disabled.then_some(()))
            .is_some()
    }

    /// The first of a node and those holding it that `of` has something for.
    fn rising<T>(&self, at: usize, of: impl Fn(usize) -> Option<T>) -> Option<(usize, T)> {
        std::iter::successors(Some(at), |&at| self.parents[at])
            .find_map(|at| of(at).map(|found| (at, found)))
    }

    /// The row or tile of a long list under a point of its block.
    pub(super) fn entry(&self, block: &Block<M>, width: u32, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x.max(0) as u32, y.max(0) as u32);
        match block {
            Block::List(rows) => {
                let (height, gap) = self.row_of(rows.detailed);
                let at = (y / (height + gap)) as usize;
                (y % (height + gap) < height && at < rows.count).then_some(at)
            }
            Block::Tiles(tiles) => {
                let (wide, high, gap) = self.tile_of(tiles.columns, width);
                let (column, row) = (x / (wide + gap), y / (high + gap));
                let at = (row * tiles.columns + column) as usize;
                let on = x % (wide + gap) < wide && y % (high + gap) < high;
                (on && column < tiles.columns && at < tiles.count).then_some(at)
            }
            _ => None,
        }
    }

    /// What answers a tap, or a finger resting, at a point of a block.
    fn answer(&self, at: usize, x: i32, y: i32, resting: bool) -> Option<M> {
        let area = self.blocks[at];
        let block = &self.nodes[at].block;
        let pick = |tap: &Option<M>, hold: &Option<M>| {
            if resting { hold.clone() } else { tap.clone() }
        };
        let tapping = (!resting).then_some(());
        match block {
            Block::Group { tap, hold, .. } => pick(tap, hold),
            Block::Item(item) if item.enabled => pick(&item.tap, &item.hold),
            Block::Button { message, .. } => tapping.map(|()| message.clone()),
            Block::Chips(chips) => {
                let on = self.chips[at].iter().position(|a| a.contains(x, y))?;
                tapping.map(|()| chips[on].message.clone())
            }
            Block::Icon { message, .. } => tapping.map(|()| message.clone()),
            Block::Rich(all) => {
                let run = self.chips[at].iter().position(|a| a.contains(x, y))?;
                pick(&all[self.pieces[at][run]].tap, &None)
            }
            Block::Figures { hold, .. } => pick(&None, hold),
            Block::Picture { tap, .. } => pick(tap, &None),
            Block::Grid(grid) => {
                let whole = Rect::new(0, 0, area.width, area.height);
                let count = grid.cells.len();
                let cell = (0..count)
                    .find(|&i| self.cell_of(whole, grid.columns, count, i).contains(x, y))?;
                pick(&grid.cells[cell].tap, &grid.cells[cell].hold)
            }
            Block::Drawing(drawing) => {
                tapping?;
                let point = Point {
                    x,
                    y,
                    width: area.width,
                    height: area.height,
                };
                drawing.tap.as_ref().map(|tap| tap(point))
            }
            Block::List(rows) => {
                let item = (rows.make)(self.entry(block, area.width, x, y)?);
                if !item.enabled {
                    return None;
                }
                pick(&item.tap, &item.hold)
            }
            Block::Tiles(tiles) => {
                let tile = (tiles.make)(self.entry(block, area.width, x, y)?);
                pick(&tile.tap, &tile.hold)
            }
            _ => None,
        }
    }

    pub fn tapped(&self, x: i32, y: i32) -> Option<Hit<M>> {
        let message = |m: &M| Some(Hit::Message(m.clone()));
        // While a question is up, nothing else is touched.
        if let (Some(dialog), Some(at)) = (&self.page.dialog, &self.dialog) {
            if at.input.is_some_and(|a| a.contains(x, y)) {
                return Some(Hit::Focus(DIALOG));
            }
            if let Some(choice) = at.choices.iter().position(|a| a.contains(x, y)) {
                return message(&dialog.choices[choice].1);
            }
            return if at.cancel.contains(x, y) {
                message(&dialog.cancel.1)
            } else if !at.panel.contains(x, y) {
                message(dialog.dismiss.as_ref().unwrap_or(&dialog.cancel.1))
            } else {
                None
            };
        }
        if let Some(panel) = self.panel {
            if let Some(at) = self.tabs.iter().position(|a| a.contains(x, y)) {
                return message(&self.page.tabs[at].1);
            }
            return (!panel.contains(x, y)).then_some(Hit::Menu);
        }
        if let Some((_, sheet)) = self.sheet()
            && !sheet.contains(x, y)
        {
            return self.page.lowered.as_ref().and_then(message);
        }
        if self.menu.is_some_and(|a| a.contains(x, y)) {
            return Some(Hit::Menu);
        }
        if self.back.is_some_and(|a| a.contains(x, y)) {
            return self.page.back.as_ref().and_then(message);
        }
        if let Some(at) = self.actions.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.actions[at].message);
        }
        if let Some(at) = self.rounds.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.rounds[at].1);
        }
        if let Some(at) = self.bar.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.bar[at].message);
        }
        if let (Some(area), Some(dock)) = (self.dock, &self.page.dock)
            && area.contains(x, y)
        {
            let point = Point {
                x: x - area.x as i32,
                y: y - area.y as i32,
                width: area.width,
                height: area.height,
            };
            return dock.tap.as_ref().map(|tap| Hit::Message(tap(point)));
        }
        if let Some(at) = self.tabs.iter().position(|a| a.contains(x, y)) {
            return message(&self.page.tabs[at].1);
        }
        // What floats over the page is in front of it.
        if self.offer.is_some_and(|a| a.contains(x, y)) {
            return self.page.offer.as_ref().and_then(|(_, m)| message(m));
        }
        if self.toast.is_some_and(|a| a.contains(x, y)) {
            return None;
        }
        if self.floating.is_some_and(|a| a.contains(x, y)) {
            return self.page.floating.as_ref().and_then(|(_, m)| message(m));
        }
        let (at, x, y) = self.block_at(x, y)?;
        match &self.nodes[at].block {
            Block::Input { .. } | Block::Editor { .. } => Some(Hit::Focus(at)),
            _ => self
                .rising(at, |of| {
                    // A group answers wherever it is touched, so the point matters only to the
                    // node that was.
                    self.answer(of, x, y, false)
                        .filter(|_| of == at || matches!(self.nodes[of].block, Block::Group { .. }))
                })
                .map(|(_, message)| Hit::Message(message)),
        }
    }

    /// Draws a ripple, `spread` of 1000 of the way, from under a finger at `(x, y)` across
    /// what it [`touched`](Self::touched).
    pub fn ripple(
        &self,
        screen: &mut crate::Screen,
        (at, row): (usize, usize),
        (x, y): (i32, i32),
        spread: u32,
    ) {
        if spread == 0 {
            return;
        }
        let area = self.pressed(at, row);
        let reach = (u64::from(area.width) * u64::from(spread.min(1000)) / 1000) as i32;
        let left = (x - reach).max(area.x as i32) as u32;
        let right = (x + reach).clamp(left as i32, (area.x + area.width) as i32) as u32;
        let top = (y - reach).max(area.y as i32) as u32;
        let bottom = (y + reach).clamp(top as i32, (area.y + area.height) as i32) as u32;
        let shown = crate::Rect::new(left, top, right - left, bottom - top);
        let round = crate::sized(24) as f32;
        screen.canvas.round(shown, round, screen.theme.text, 24);
    }

    /// What under a finger would answer a tap, to be drawn as pressed: a block, and the row
    /// of it if it is a list.
    pub fn touched(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        if self.covered() {
            return None;
        }
        let (at, x, y) = self.block_at(x, y)?;
        self.rising(at, |of| {
            let block = &self.nodes[of].block;
            match block {
                Block::Group { tap, .. } => tap.as_ref().map(|_| 0),
                _ if of != at => None,
                Block::Item(item) => item.tap.as_ref().filter(|_| item.enabled).map(|_| 0),
                Block::Button { .. } | Block::Icon { .. } => Some(0),
                Block::List(rows) => {
                    self.entry(block, self.blocks[of].width, x, y)
                        .filter(|&row| {
                            let item = (rows.make)(row);
                            item.enabled && item.tap.is_some()
                        })
                }
                _ => None,
            }
        })
    }

    /// The message of swiping away the row under a point.
    pub(crate) fn dismissed(&self, x: i32, y: i32) -> Option<M> {
        if self.covered() {
            return None;
        }
        let (at, x, y) = self.block_at(x, y)?;
        let block = &self.nodes[at].block;
        match block {
            Block::Item(item) => item.dismiss.clone().filter(|_| item.enabled),
            Block::List(rows) => {
                let item = (rows.make)(self.entry(block, self.blocks[at].width, x, y)?);
                item.dismiss.filter(|_| item.enabled)
            }
            _ => None,
        }
    }

    /// The tab next to the one chosen: the one after (1) or before (-1), if there is one.
    pub(crate) fn beside(&self, by: isize) -> Option<M> {
        // Places at the side are not swiped between, as none is beside another.
        if self.covered() || self.sheet().is_some() || self.page.side {
            return None;
        }
        let to = self.page.tab.checked_add_signed(by)?;
        self.page.tabs.get(to).map(|tab| tab.1.clone())
    }

    /// The message of what a finger is resting on.
    pub fn held(&self, x: i32, y: i32) -> Option<M> {
        if self.covered() {
            return None;
        }
        let (at, x, y) = self.block_at(x, y)?;
        self.rising(at, |of| {
            self.answer(of, x, y, true)
                .filter(|_| of == at || matches!(self.nodes[of].block, Block::Group { .. }))
        })
        .map(|(_, message)| message)
    }

    /// The symbol button under a finger, whose name a finger resting there shows.
    pub(crate) fn icon_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.covered() {
            return None;
        }
        let (at, ..) = self.block_at(x, y)?;
        matches!(self.nodes[at].block, Block::Icon { .. }).then_some(at)
    }

    /// The part under a finger that has something to say of itself, and what it says.
    pub(crate) fn tip_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.covered() {
            return None;
        }
        let (at, ..) = self.block_at(x, y)?;
        self.rising(at, |of| self.tip_of(of)).map(|(of, _)| of)
    }

    /// What the part at `at` says of itself.
    pub(crate) fn tip_of(&self, at: usize) -> Option<&str> {
        self.nodes.get(at)?.tip.as_deref()
    }

    /// The slider under a finger.
    pub(crate) fn slider_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.covered() {
            return None;
        }
        let (at, ..) = self.block_at(x, y)?;
        matches!(self.nodes[at].block, Block::Slider { .. }).then_some(at)
    }

    /// The message of the slider `at` being set by a finger `x` across the screen.
    pub(crate) fn slide(&self, at: usize, x: i32) -> Option<M> {
        let Block::Slider { changed, .. } = self.nodes.get(at).map(|node| &node.block)? else {
            return None;
        };
        let (area, inset) = (self.blocks[at], self.units.px(super::SLIDER_INSET));
        let width = area.width.saturating_sub(inset * 2);
        let track = Rect::new(area.x + inset, area.y, width, area.height);
        Some(changed(crate::along(track, x)))
    }

    /// The message of a finger lifting from the slider or drawing `at`.
    pub(crate) fn released(&self, at: usize) -> Option<M> {
        match &self.nodes.get(at)?.block {
            Block::Slider { released, .. } => released.clone(),
            Block::Drawing(drawing) => drawing.lifted.as_deref().cloned(),
            _ => None,
        }
    }

    /// The drawing under a finger that takes hold of it.
    pub(crate) fn canvas_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.covered() || self.sheet().is_some() {
            return None;
        }
        let (at, ..) = self.block_at(x, y)?;
        matches!(&self.nodes[at].block, Block::Drawing(d) if d.touch.is_some()).then_some(at)
    }

    /// The message of a finger having gone from one point of the screen to another while it
    /// has hold of the drawing `at`.
    pub(crate) fn traced(&self, at: usize, from: (i32, i32), to: (i32, i32)) -> Option<M> {
        let Block::Drawing(drawing) = &self.nodes.get(at)?.block else {
            return None;
        };
        let area = self.blocks[at];
        // It may have gone outside, so this is not what is under it.
        let point = |(x, y): (i32, i32)| Point {
            x: x - area.x as i32,
            y: y - self.view.y as i32 + self.scroll as i32 + self.shift[at] - area.y as i32,
            width: area.width,
            height: area.height,
        };
        drawing.touch.map(|touch| touch(point(from), point(to)))
    }

    /// The message of a swipe that began at a point, if what the application drew there takes
    /// it.
    pub(crate) fn swiped(&self, x: i32, y: i32, dx: i32, dy: i32) -> Option<M> {
        if self.covered() || self.sheet().is_some() {
            return None;
        }
        let (at, ..) = self.block_at(x, y)?;
        match &self.nodes[at].block {
            Block::Drawing(drawing) => drawing.swipe.map(|swipe| swipe(dx, dy)),
            _ => None,
        }
    }

    /// The message of a gesture, if the page shows a picture to move about.
    pub(crate) fn gesture(&self, gesture: Gesture) -> Option<M> {
        if self.covered() || self.sheet().is_some() {
            return None;
        }
        self.nodes.iter().find_map(|node| match &node.block {
            Block::Viewer(viewer) => Some((viewer.gesture)(gesture)),
            _ => None,
        })
    }

    /// The message of a drag, if what the application drew takes it.
    pub(crate) fn dragged(&self, x: i32, y: i32, dy: i32) -> Option<M> {
        if self.covered() || self.sheet().is_some() {
            return None;
        }
        // Only a finger that landed on it: elsewhere the page scrolls.
        let (at, ..) = self.block_at(x, y)?;
        match &self.nodes[at].block {
            Block::Drawing(drawing) => drawing.drag.map(|drag| drag(dy)),
            _ => None,
        }
    }
}
