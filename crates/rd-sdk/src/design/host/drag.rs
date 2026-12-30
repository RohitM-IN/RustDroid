//! What follows a finger as it drags: a row or a page swiped across, the side panel drawn
//! out, the top pulled down, and a row moved by its handle.

use super::{App, Host};
use crate::design::{Layout, Page};
use crate::{Rect, Screen};

/// How far the finger that is down has taken what it drags.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct Pull {
    /// A finger is down, so that what moves is not what flies on by itself.
    pub(super) held: bool,
    pub(super) across: i32,
    /// How far in all it has moved up or down.
    pub(super) along: u32,
    /// Past the top of the page.
    pub(super) down: u32,
}

/// How far the top is pulled, in units, before letting go asks to refresh.
const PULL: u32 = 96;

impl Pull {
    /// How far across, once the drag is more across than it is down.
    fn sideways(&self) -> i32 {
        let far = self.across.unsigned_abs();
        if far > crate::sized(32) && far > self.along * 2 {
            self.across
        } else {
            0
        }
    }
}

impl<A: App> Host<A> {
    /// Which way the page is to scroll for a row held near its top (-1) or bottom (1).
    pub(super) fn edge(&self) -> i32 {
        let Some((_, y)) = self.moving else {
            return 0;
        };
        let area = crate::area();
        let near = crate::sized(160) as i32;
        if y < area.y as i32 + near + crate::sized(120) as i32 {
            -1
        } else {
            i32::from(y > (area.y + area.height) as i32 - near)
        }
    }

    /// Scrolls a step that way, as far as there is page to see.
    pub(super) fn edge_scroll(&mut self) {
        let way = self.edge();
        if way == 0 {
            return;
        }
        let most = self.lay(&self.app.page()).most();
        let to = i64::from(self.scroll) + i64::from(way) * i64::from(crate::sized(12));
        self.scroll = to.clamp(0, i64::from(most)) as u32;
    }

    /// How far out a finger has drawn the side panel, out of 1000.
    pub(super) fn drawn_out(&self, page: &Page<A::Msg>) -> u32 {
        let dx = self.pull.sideways();
        if !page.side || self.motion.is_open() || dx <= 0 {
            return 0;
        }
        (dx as u32 * 1000 / crate::sized(560).max(1)).min(1000)
    }

    /// Moves what was drawn as far as the finger has taken it.
    pub(super) fn follow_finger(
        &self,
        screen: &mut Screen,
        layout: &Layout<'_, A::Msg>,
        page: &Page<A::Msg>,
    ) {
        if let Some((at, y)) = self.moving {
            let (row, line) = layout.dragging(at, y);
            let theme = screen.theme;
            screen.canvas.round(row, 0.0, theme.accent, 40);
            if let Some(line) = line {
                screen.canvas.round(line, 0.0, theme.accent, 255);
            }
        }
        let dx = self.pull.sideways();
        let (x, y, scrolled) = self.from;
        let y = y - (i64::from(self.scroll) - i64::from(scrolled)) as i32;
        // Nothing is beside a place of the side panel, so only rows move there.
        if dx != 0
            && let Some(area) = layout.swipes(x, y, dx)
        {
            screen.canvas.shift(area, dx, screen.theme.bottom);
        }
        let stretch = self.motion.stretch();
        if stretch != 0 {
            screen
                .canvas
                .shift_down(layout.view(), stretch, screen.theme.bottom);
        }
        // What is pressed ripples out from under the finger.
        let spread = self.motion.ripple();
        if let Some((x, y)) = self.finger
            && spread > 0
            && let Some((at, row)) = layout.touched(x, y)
        {
            let area = layout.pressed(at, row);
            let reach = (u64::from(area.width) * u64::from(spread) / 1000) as i32;
            let left = (x - reach).max(area.x as i32) as u32;
            let right = (x + reach).clamp(left as i32, (area.x + area.width) as i32) as u32;
            let top = (y - reach).max(area.y as i32) as u32;
            let bottom = (y + reach).clamp(top as i32, (area.y + area.height) as i32) as u32;
            let shown = Rect::new(left, top, right - left, bottom - top);
            let round = crate::sized(24) as f32;
            screen.canvas.round(shown, round, screen.theme.text, 24);
        }
        self.pulled(screen, page);
    }

    /// The mark of the top being pulled, or of what that asked for being under way.
    fn pulled(&self, screen: &mut Screen, page: &Page<A::Msg>) {
        let Some((busy, _)) = &page.refresh else {
            return;
        };
        let far = crate::sized(PULL * 2);
        if !busy && self.pull.down == 0 {
            return;
        }
        let area = crate::area();
        let middle = (area.x + area.width / 2, crate::sized(200));
        let size = crate::sized(72);
        let at = Rect::new(middle.0 - size / 2, middle.1 - size / 2, size, size);
        let theme = screen.theme;
        screen
            .canvas
            .round(at, size as f32 / 2.0, theme.bottom, 255);
        let turn = if *busy {
            self.motion.turn
        } else {
            self.pull.down.min(far) * 8 / far.max(1)
        };
        crate::design::paint::spin(screen, at, turn);
    }

    /// The finger lifted after dragging: `true` if pulling the top asked for a refresh.
    pub(super) fn let_go(&mut self, page: &Page<A::Msg>) -> Option<A::Msg> {
        let pulled = self.pull.down >= crate::sized(PULL * 2);
        match &page.refresh {
            Some((false, message)) if pulled => Some(message.clone()),
            _ => None,
        }
    }
}
