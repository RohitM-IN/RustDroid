//! Where pointer and keys go, and the events clients collect.

use crate::{
    BACK_AFTER, BACKLOG, BUTTON, EDGE, FIRST_BUTTON, Manager, NEXT_SONG, Owner, PLAY_PAUSE, POWER,
    PREVIOUS_SONG, PRINT_SCREEN, QUEUE, Surface, VOLUME_DOWN, VOLUME_UP,
};
use rd_hal::{InputEvent, POINTER_SIZE};
use rd_interfaces::window::{Event, MediaKey, Phase, Placement, keyboard_headroom};

impl Manager {
    /// Asks the system bar to take one.
    fn ask_for_screenshot(&mut self) {
        let bar = |s: &&Surface| Some(s.owner.uid) == self.bar;
        if let Some(surface) = self.surfaces.iter().find(bar).map(|s| s.id) {
            self.send(surface, Event::Screenshot { surface });
        }
    }

    pub(crate) fn send(&mut self, id: u32, event: Event) {
        let Some(surface) = self.surfaces.iter().find(|s| s.id == id) else {
            return;
        };
        let queue = self.events.entry(surface.owner).or_default();
        if queue.len() == QUEUE {
            queue.pop_front();
        }
        queue.push_back(event);
    }

    /// Takes every waiting event.
    pub fn take_events(&mut self, owner: Owner) -> Vec<Event> {
        let queue = self.events.get_mut(&owner);
        queue.map_or_else(Vec::new, |q| q.drain(..).collect())
    }

    pub fn has_event(&self, owner: Owner) -> bool {
        self.events.get(&owner).is_some_and(|q| !q.is_empty())
    }

    /// The pointer position in pixels.
    pub(crate) fn cursor(&self) -> Option<(u32, u32)> {
        let pixel = |position: u16, size: u32| {
            let max = u64::from(u16::MAX);
            ((u64::from(position) * u64::from(size - 1) + max / 2) / max) as u32
        };
        self.pointer
            .map(|(x, y)| (pixel(x, self.screen.0), pixel(y, self.screen.1)))
    }

    /// The topmost visible surface under a pixel.
    pub(crate) fn surface_at(&self, x: u32, y: u32) -> Option<u32> {
        let raised = self.raised();
        self.surfaces
            .iter()
            .rev()
            .find(|s| {
                s.pixels.is_some()
                    && raised.is_none_or(|uid| s.owner.uid == uid)
                    && self.shown(s.owner.uid)
                    && x >= s.at.x
                    && y >= s.at.y
                    && x - s.at.x < s.at.width
                    && y - s.at.y < s.at.height
                    // Only the keys themselves take what is pressed.
                    && (Some(s.owner.uid) != self.keyboard || y - s.at.y >= keyboard_headroom())
            })
            .map(|s| s.id)
    }

    /// Pressing on a surface raises and focuses it; pressing elsewhere removes focus.
    pub(crate) fn focus_on(&mut self, id: Option<u32>) {
        let raisable = |s: &Surface| Some(s.id) == id && Some(s.owner.uid) != self.home;
        if let Some(index) = self.surfaces.iter().position(raisable)
            && index + 1 != self.surfaces.len()
        {
            let surface = self.surfaces.remove(index);
            self.damage.push(surface.at);
            self.surfaces.push(surface);
            self.restack();
        }
        if self.focus == id {
            return;
        }
        for (surface, focused) in [(self.focus, false), (id, true)] {
            if let Some(surface) = surface {
                self.send(surface, Event::Focus { surface, focused });
            }
        }
        self.focus = id;
    }

    pub(crate) fn button(&mut self, pressed: bool) {
        let Some((x, y)) = self.cursor() else { return };
        let target = if pressed {
            let under = self.surface_at(x, y);
            // Typing leaves the focus where it is.
            if !under.is_some_and(|id| self.is_keyboard(id)) {
                self.focus_on(under);
            }
            self.grab = under;
            let home = self
                .surfaces
                .iter()
                .any(|s| Some(s.id) == under && Some(s.owner.uid) == self.home);
            self.pressed_home = home.then_some((x, y));
            // A press at a side is kept back until it is clear whether it goes back.
            let side = x < EDGE || x >= self.screen.0.saturating_sub(EDGE);
            if self.back_gesture && side && under.is_some_and(|id| self.goes_back(id)) {
                self.edge = Some((x, y));
                return;
            }
            under
        } else {
            self.give_up_edge();
            self.grab.take()
        };
        let Some(id) = target else { return };
        self.send_button(id, (x, y), pressed);
    }

    fn send_button(&mut self, id: u32, (x, y): (u32, u32), pressed: bool) {
        let Some(at) = self.surfaces.iter().find(|s| s.id == id).map(|s| s.at) else {
            return;
        };
        // A release may happen outside the surface.
        let event = Event::Button {
            surface: id,
            x: i64::from(x) as i32 - at.x as i32,
            y: i64::from(y) as i32 - at.y as i32,
            pressed,
        };
        self.send(id, event);
    }

    fn is_keyboard(&self, id: u32) -> bool {
        let mut surfaces = self.surfaces.iter();
        surfaces.any(|s| s.id == id && Some(s.owner.uid) == self.keyboard)
    }

    /// Whether a swipe from the side means going back there: not on the bar, a dialog or the
    /// lock screen.
    fn goes_back(&self, id: u32) -> bool {
        let uid = self
            .surfaces
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.owner.uid);
        uid.is_some()
            && uid != self.raised()
            && ![self.bar, self.dialog, self.lock, self.keyboard].contains(&uid)
    }

    /// The press kept back was not a swipe after all: it is passed on as it happened.
    fn give_up_edge(&mut self) {
        if let Some((at, id)) = self.edge.take().zip(self.grab) {
            self.send_button(id, at, true);
        }
    }

    /// Follows a finger that started at a side. True while the surface is told nothing.
    fn follow_edge(&mut self) -> bool {
        let Some(((from_x, from_y), (x, y))) = self.edge.zip(self.cursor()) else {
            return false;
        };
        let across = x.abs_diff(from_x);
        let along = y.abs_diff(from_y);
        if across >= BACK_AFTER && across > along {
            self.edge = None;
            if let Some(surface) = self.grab.take() {
                self.send(surface, Event::Back { surface });
            }
            return true;
        }
        if along >= EDGE && along > across {
            // Scrolling that happened to start at the side.
            self.give_up_edge();
            return false;
        }
        true
    }

    pub(crate) fn damage_pointer(&mut self) {
        if let Some((x, y)) = self.cursor() {
            self.damage.push(Placement {
                x,
                y,
                width: POINTER_SIZE.0,
                height: POINTER_SIZE.1,
            });
        }
    }

    /// Tells the pressed surface where the pointer is now.
    pub(crate) fn drag(&mut self) {
        if self.follow_edge() {
            return;
        }
        let Some(((x, y), id)) = self.cursor().zip(self.grab) else {
            return;
        };
        let Some(surface) = self.surfaces.iter().find(|s| s.id == id) else {
            return;
        };
        let event = Event::Motion {
            surface: id,
            x: x as i32 - surface.at.x as i32,
            y: y as i32 - surface.at.y as i32,
        };
        let queue = self.events.entry(surface.owner).or_default();
        // Every position matters to a drawing, but not once the client lags far behind.
        if queue.len() >= BACKLOG
            && matches!(queue.back(), Some(Event::Motion { surface, .. }) if *surface == id)
        {
            queue.pop_back();
        }
        self.send(id, event);
    }

    /// The first finger down is the pointer. Others go to the surface it pressed, so that two
    /// fingers are always one window's gesture.
    fn touch(&mut self, finger: u8, (x, y): (u16, u16), phase: Phase) {
        if phase == Phase::Down && self.fingers.is_empty() {
            self.damage_pointer();
            (self.pointer, self.touching) = (Some((x, y)), true);
            self.primary = Some(finger);
            self.button(true);
            self.fingers.insert(finger, self.grab);
            return;
        }
        if self.primary == Some(finger) {
            self.pointer = Some((x, y));
            match phase {
                Phase::Move => self.drag(),
                Phase::Up => {
                    self.button(false);
                    self.primary = None;
                    self.fingers.remove(&finger);
                }
                Phase::Down => {}
            }
            return;
        }
        let target = match phase {
            Phase::Down => {
                // Two fingers are not a swipe from the side.
                self.give_up_edge();
                self.edge = None;
                let under = self.fingers.values().flatten().next().copied();
                self.fingers.insert(finger, under);
                under
            }
            Phase::Move => self.fingers.get(&finger).copied().flatten(),
            Phase::Up => self.fingers.remove(&finger).flatten(),
        };
        let Some(surface) = target else { return };
        let Some(s) = self.surfaces.iter().find(|s| s.id == surface) else {
            return;
        };
        let max = u64::from(u16::MAX);
        let pixel = |position: u16, size: u32| {
            ((u64::from(position) * u64::from(size - 1) + max / 2) / max) as i32
        };
        let event = Event::Finger {
            surface,
            finger,
            x: pixel(x, self.screen.0) - s.at.x as i32,
            y: pixel(y, self.screen.1) - s.at.y as i32,
            phase,
        };
        let queue = self.events.entry(s.owner).or_default();
        let stale = |e: &Event| matches!(e, Event::Finger { finger: f, phase: Phase::Move, .. } if *f == finger);
        if phase == Phase::Move && queue.len() >= BACKLOG && queue.back().is_some_and(stale) {
            queue.pop_back();
        }
        self.send(surface, event);
    }

    /// Routes input. Returns whether the screen changed.
    pub fn input(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::Touch {
                finger,
                x,
                y,
                phase,
            } => {
                self.touch(finger, (x, y), phase);
                true
            }
            InputEvent::Pointer { x, y } => {
                self.damage_pointer();
                (self.pointer, self.touching) = (Some((x, y)), false);
                self.damage_pointer();
                self.drag();
                true
            }
            InputEvent::Key {
                code: BUTTON,
                value,
            } if value != 2 => {
                self.button(value == 1);
                true
            }
            InputEvent::Key { code: POWER, value } => {
                self.power = value != 0;
                false
            }
            // Power and volume down together, as on Android, or the key a keyboard has for it.
            InputEvent::Key {
                code: PRINT_SCREEN,
                value,
            } => {
                if value == 1 {
                    self.ask_for_screenshot();
                }
                false
            }
            InputEvent::Key {
                code: VOLUME_DOWN,
                value,
            } if self.power => {
                if value == 1 {
                    self.ask_for_screenshot();
                }
                false
            }
            // The system's, so no application hears them. A held key goes on stepping.
            InputEvent::Key {
                code: code @ (VOLUME_DOWN | VOLUME_UP),
                value,
            } => {
                let bar = |s: &&Surface| Some(s.owner.uid) == self.bar;
                if let Some(surface) = self.surfaces.iter().find(bar).map(|s| s.id)
                    && value != 0
                {
                    let up = code == VOLUME_UP;
                    self.send(surface, Event::Volume { surface, up });
                }
                false
            }
            InputEvent::Key {
                code: code @ (NEXT_SONG | PLAY_PAUSE | PREVIOUS_SONG),
                value,
            } => {
                let bar = |s: &&Surface| Some(s.owner.uid) == self.bar;
                if let Some(surface) = self.surfaces.iter().find(bar).map(|s| s.id)
                    && value == 1
                {
                    let key = match code {
                        NEXT_SONG => MediaKey::Next,
                        PREVIOUS_SONG => MediaKey::Previous,
                        _ => MediaKey::PlayPause,
                    };
                    self.send(surface, Event::Media { surface, key });
                }
                false
            }
            InputEvent::Key { code, value } => {
                if let Some(surface) = self.focus.filter(|_| code < FIRST_BUTTON) {
                    self.send(
                        surface,
                        Event::Key {
                            surface,
                            code,
                            value,
                        },
                    );
                }
                false
            }
        }
    }
}
