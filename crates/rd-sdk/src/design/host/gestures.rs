//! Dragging the page or what is on it, and swiping.

use super::App;
use super::Host;
use super::has_viewer;
use crate::Device;
use crate::design::Gesture;

impl<A: App> Host<A> {
    pub(super) fn on_drag(&mut self, dy: i32) {
        self.finger = None;
        let page = self.app.page();
        if self.pull.held {
            self.pull.along += dy.unsigned_abs();
        }
        if self.motion.is_open() {
            let most = i64::from(self.lay(&page).menu_room().0);
            self.menu = (i64::from(self.menu) - i64::from(dy)).clamp(0, most) as u32;
            return;
        }
        let layout = self.lay(&page);
        // A box under the finger scrolls first, and the page once the box is at its end.
        let (x, y, scrolled) = self.from;
        let y = y - (i64::from(self.scroll) - i64::from(scrolled)) as i32;
        if let Some((id, to)) = layout.drag_box(x, y, dy, &self.boxes) {
            self.boxes.retain(|(of, _)| *of != id);
            self.boxes.push((id, to));
            return;
        }
        // A picture moves, or what was drawn takes it; otherwise the page scrolls.
        let gesture = layout.gesture(Gesture::Pan(0, dy));
        let message = gesture.or_else(|| layout.dragged(x, y, dy));
        let most = layout.most();
        match message {
            Some(message) => self.send(message, &mut Device),
            None if page.lowered.is_none() => {
                // Past the top it is pulled, by a finger that is still there.
                if self.pull.held && page.refresh.is_some() && self.scroll == 0 {
                    let down = i64::from(self.pull.down) + i64::from(dy);
                    self.pull.down = down.max(0) as u32;
                }
                let to = i64::from(self.scroll) - i64::from(dy);
                // Past an end it stretches a little, under a finger. The top of a page that
                // is pulled to refresh has its own mark.
                let past_top = to < 0 && page.refresh.is_none();
                if self.pull.held && most > 0 && (past_top || to > i64::from(most)) {
                    self.motion.pull_past(dy / 4, crate::sized(64) as i32);
                }
                self.scroll = to.clamp(0, i64::from(most)) as u32;
            }
            None => {}
        }
    }

    pub(super) fn on_swipe(&mut self, dx: i32, dy: i32) {
        self.motion.press(false);
        self.finger = None;
        let drawn = self.drawn_out(&self.app.page());
        let refresh = self.let_go(&self.app.page());
        self.pull = Default::default();
        if let Some(message) = refresh {
            self.send(message, &mut Device);
            return;
        }
        // What the application drew may take a swipe in any direction.
        let page = self.app.page();
        let (x, y, scrolled) = self.from;
        let y = y - (i64::from(self.scroll) - i64::from(scrolled)) as i32;
        if !self.motion.is_open()
            && let Some(message) = self.lay(&page).swiped(x, y, dx, dy)
        {
            self.send(message, &mut Device);
            return;
        }
        if dx.abs() <= crate::sized(120) as i32 || dx.abs() <= dy.abs() * 2 {
            return;
        }
        // The side panel is swiped away, and nothing under it is.
        if self.motion.is_open() {
            if dx < 0 {
                self.motion.open(false);
            }
            return;
        }
        let by = if dx < 0 { 1 } else { -1 };
        if self.gesture(Gesture::Swipe(by)) {
            return;
        }
        // The row the finger landed on, wherever the page has scrolled to since. Failing
        // that, the tab beside this one.
        let page = self.app.page();
        let (x, y, scrolled) = self.from;
        let y = y - (i64::from(self.scroll) - i64::from(scrolled)) as i32;
        let layout = self.lay(&page);
        if let Some(message) = layout.dismissed(x, y).or_else(|| layout.beside(by)) {
            self.send(message, &mut Device);
        } else if page.side && dx > 0 && !page.dialog_is_up() {
            // A swipe across draws the side panel out.
            self.menu = 0;
            self.motion.open_from(drawn);
        }
    }

    /// `true` if the page shows a picture that took it.
    pub(super) fn gesture(&mut self, gesture: Gesture) -> bool {
        let page = self.app.page();
        if !has_viewer(&page) {
            return false;
        }
        let message = self.lay(&page).gesture(gesture);
        let taken = message.is_some();
        if let Some(message) = message {
            self.send(message, &mut Device);
        }
        taken
    }
}
