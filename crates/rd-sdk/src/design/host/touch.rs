//! What a finger that lands, rests, moves and lifts does.

use super::App;
use super::Host;
use super::drag;
use super::typing;
use crate::Device;
use crate::design::Hit;

impl<A: App> Host<A> {
    pub(super) fn on_tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.motion.press(false);
        self.finger = None;
        self.pull = Default::default();
        self.picked = None;
        let page = self.app.page();
        match self.lay(&page).tapped(x, y) {
            Some(Hit::Message(message)) => {
                // What is chosen from the side panel puts it away.
                self.motion.open(false);
                self.send(message, device);
            }
            Some(Hit::Menu) => {
                self.menu = 0;
                self.motion.open(!self.motion.is_open());
            }
            Some(Hit::Focus(at)) => {
                // The cursor goes where the finger did, in the text as it was shown.
                let shown = (self.focused(&page) == Some(at))
                    .then(|| self.caret_in(&page, at))
                    .flatten();
                let fonts = crate::fonts();
                let caret = self.lay(&page).cursor(shown).caret_at(&fonts, x, y);
                self.focus = typing::id_of(&page, at);
                self.caret = self.focus.zip(caret);
            }
            None => {}
        }
    }

    pub(super) fn on_hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
        self.finger = None;
        let page = self.app.page();
        let layout = self.lay(&page);
        if let Some(at) = layout.icon_at(x, y) {
            self.tip = page.tree.get(at).map(|node| node.id);
            return true;
        }
        if self.select(&page, x, y) {
            return true;
        }
        let held = layout.held(x, y);
        if held.is_none()
            && let Some(at) = layout.tip_at(x, y)
        {
            self.tip = page.tree.get(at).map(|node| node.id);
            return true;
        }
        let took = held.is_some();
        if let Some(message) = held {
            self.send(message, device);
        }
        took
    }

    pub(super) fn on_grab(&mut self, x: i32, y: i32) -> bool {
        let page = self.app.page();
        let layout = self.lay(&page);
        let canvas = layout.canvas_at(x, y);
        self.tracing = canvas.map(|_| (x, y));
        self.sliding = canvas.or_else(|| layout.slider_at(x, y));
        self.moving = layout.handle_at(x, y).map(|at| (at, y));
        self.stretching = self.end_at(&page, x, y);
        self.motion.press(true);
        let taken = self.sliding.is_some() || self.moving.is_some() || self.stretching.is_some();
        self.pull = drag::Pull {
            held: !taken,
            ..Default::default()
        };
        // Every touch comes this way first, taken hold of or not.
        self.tip = None;
        self.finger = (!taken).then_some((x, y));
        self.from = (x, y, self.scroll);
        taken
    }

    pub(super) fn on_slide(&mut self, x: i32, y: i32, device: &mut Device) {
        if let Some(fixed) = self.stretching {
            self.stretch(fixed, x, y);
        }
        if let Some((_, to)) = &mut self.moving {
            *to = y;
        }
        let page = self.app.page();
        let traced = self.tracing.replace((x, y));
        let message = self.sliding.and_then(|at| match traced {
            Some(from) => self.lay(&page).traced(at, from, (x, y)),
            None => self.lay(&page).slide(at, x),
        });
        if traced.is_none() {
            self.tracing = None;
        }
        if let Some(message) = message {
            self.send(message, device);
        }
    }

    pub(super) fn on_release(&mut self, x: i32, y: i32, device: &mut Device) {
        self.motion.press(false);
        self.on_slide(x, y, device);
        if let Some(at) = self.sliding.take() {
            let page = self.app.page();
            if let Some(message) = self.lay(&page).released(at) {
                self.send(message, device);
            }
        }
        self.stretching = None;
        if let Some((at, y)) = self.moving.take() {
            let page = self.app.page();
            if let Some(message) = self.lay(&page).dropped(at, y) {
                self.send(message, device);
            }
        }
    }
}
