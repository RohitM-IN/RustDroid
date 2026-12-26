//! Window management: surfaces, stacking, focus and input routing. No I/O, so it can be tested.

use rd_hal::{Frame, InputEvent, Layer};
use rd_interfaces::window::{Event, Placement};
use rd_ipc_core::CallError;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// `BTN_LEFT`; a finger on a touch screen will report the same way.
const BUTTON: u16 = 272;
/// Keys below this are keyboard keys; above are mouse and tablet buttons.
const FIRST_BUTTON: u16 = 256;
const SURFACES_PER_USER: usize = 4;
const SURFACES: usize = 16;
/// A client that does not collect events loses the oldest.
const QUEUE: usize = 64;

/// The process that created a surface, as the kernel reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner {
    pub pid: i32,
    pub uid: u32,
}

struct Surface {
    id: u32,
    owner: Owner,
    at: Placement,
    /// Empty until the first commit, and until then neither drawn nor clickable.
    pixels: Option<Arc<Vec<u8>>>,
}

pub struct Manager {
    screen: (u32, u32),
    background: u32,
    /// Surfaces of this user stay beneath all others.
    home: Option<u32>,
    /// Bottom first.
    surfaces: Vec<Surface>,
    last_id: u32,
    focus: Option<u32>,
    /// The surface that was pressed keeps the pointer until release.
    grab: Option<u32>,
    pointer: Option<(u16, u16)>,
    events: HashMap<Owner, VecDeque<Event>>,
}

impl Manager {
    pub fn new(width: u32, height: u32, background: u32) -> Self {
        Self {
            screen: (width, height),
            background,
            home: None,
            surfaces: Vec::new(),
            last_id: 0,
            focus: None,
            grab: None,
            pointer: None,
            events: HashMap::new(),
        }
    }

    /// Keeps the surfaces of the launcher's user at the bottom.
    pub fn with_home(mut self, uid: u32) -> Self {
        self.home = Some(uid);
        self
    }

    pub fn screen(&self) -> (u32, u32) {
        self.screen
    }

    pub fn create(&mut self, owner: Owner, at: Placement) -> Result<u32, CallError> {
        let (width, height) = self.screen;
        let fits = (1..=width).contains(&at.width)
            && (1..=height).contains(&at.height)
            && at.x < width
            && at.y < height;
        if !fits {
            return Err(CallError::InvalidArguments);
        }
        let held = self.surfaces.iter().filter(|s| s.owner.uid == owner.uid);
        if held.count() >= SURFACES_PER_USER || self.surfaces.len() >= SURFACES {
            return Err(CallError::Failed("too many surfaces".into()));
        }
        self.last_id += 1;
        let surface = Surface {
            id: self.last_id,
            owner,
            at,
            pixels: None,
        };
        if Some(owner.uid) == self.home {
            self.surfaces.insert(0, surface);
        } else {
            self.surfaces.push(surface);
        }
        self.events.entry(owner).or_default();
        Ok(self.last_id)
    }

    /// Only the owner may touch a surface. Others are told it does not exist.
    fn owned(&mut self, owner: Owner, id: u32) -> Result<&mut Surface, CallError> {
        self.surfaces
            .iter_mut()
            .find(|s| s.id == id && s.owner == owner)
            .ok_or_else(|| CallError::Failed("no such surface".into()))
    }

    /// The size a buffer committed to this surface must have.
    pub fn size(&mut self, owner: Owner, id: u32) -> Result<(u32, u32), CallError> {
        let at = self.owned(owner, id)?.at;
        Ok((at.width, at.height))
    }

    pub fn commit(&mut self, owner: Owner, id: u32, pixels: Vec<u8>) -> Result<(), CallError> {
        let surface = self.owned(owner, id)?;
        if pixels.len() as u64 != u64::from(surface.at.width) * u64::from(surface.at.height) * 4 {
            return Err(CallError::InvalidArguments);
        }
        surface.pixels = Some(Arc::new(pixels));
        Ok(())
    }

    pub fn destroy(&mut self, owner: Owner, id: u32) -> Result<(), CallError> {
        self.owned(owner, id)?;
        self.remove(|s| s.id == id);
        Ok(())
    }

    fn remove(&mut self, gone: impl Fn(&Surface) -> bool) -> bool {
        let before = self.surfaces.len();
        self.surfaces.retain(|s| !gone(s));
        let exists = |id: &u32| self.surfaces.iter().any(|s| s.id == *id);
        self.focus = self.focus.filter(exists);
        self.grab = self.grab.filter(exists);
        self.surfaces.len() != before
    }

    /// Forgets clients that have exited. Returns whether the screen changed.
    pub fn retain_clients(&mut self, alive: impl Fn(Owner) -> bool) -> bool {
        self.events.retain(|&owner, _| alive(owner));
        self.remove(|s| !alive(s.owner))
    }

    fn send(&mut self, id: u32, event: Event) {
        let Some(surface) = self.surfaces.iter().find(|s| s.id == id) else {
            return;
        };
        let queue = self.events.entry(surface.owner).or_default();
        if queue.len() == QUEUE {
            queue.pop_front();
        }
        queue.push_back(event);
    }

    pub fn next_event(&mut self, owner: Owner) -> Option<Event> {
        self.events.get_mut(&owner)?.pop_front()
    }

    pub fn has_event(&self, owner: Owner) -> bool {
        self.events.get(&owner).is_some_and(|q| !q.is_empty())
    }

    /// The pointer position in pixels.
    fn cursor(&self) -> Option<(u32, u32)> {
        let pixel = |position: u16, size: u32| {
            let max = u64::from(u16::MAX);
            ((u64::from(position) * u64::from(size - 1) + max / 2) / max) as u32
        };
        self.pointer
            .map(|(x, y)| (pixel(x, self.screen.0), pixel(y, self.screen.1)))
    }

    /// The topmost visible surface under a pixel.
    fn surface_at(&self, x: u32, y: u32) -> Option<u32> {
        self.surfaces
            .iter()
            .rev()
            .find(|s| {
                s.pixels.is_some()
                    && x >= s.at.x
                    && y >= s.at.y
                    && x - s.at.x < s.at.width
                    && y - s.at.y < s.at.height
            })
            .map(|s| s.id)
    }

    /// Pressing on a surface raises and focuses it; pressing elsewhere removes focus.
    fn focus_on(&mut self, id: Option<u32>) {
        let raisable = |s: &Surface| Some(s.id) == id && Some(s.owner.uid) != self.home;
        if let Some(index) = self.surfaces.iter().position(raisable) {
            let surface = self.surfaces.remove(index);
            self.surfaces.push(surface);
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

    fn button(&mut self, pressed: bool) {
        let Some((x, y)) = self.cursor() else { return };
        let target = if pressed {
            let under = self.surface_at(x, y);
            self.focus_on(under);
            self.grab = under;
            under
        } else {
            self.grab.take()
        };
        let Some(id) = target else { return };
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

    /// Routes input. Returns whether the screen changed.
    pub fn input(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::Pointer { x, y } => {
                self.pointer = Some((x, y));
                true
            }
            InputEvent::Key {
                code: BUTTON,
                value,
            } if value != 2 => {
                self.button(value == 1);
                true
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

    /// Everything on screen now. Cheap: pixels are shared, not copied.
    pub fn frame(&self) -> Frame {
        Frame {
            background: self.background,
            layers: self
                .surfaces
                .iter()
                .filter_map(|s| {
                    s.pixels.as_ref().map(|pixels| Layer {
                        x: s.at.x,
                        y: s.at.y,
                        width: s.at.width,
                        height: s.at.height,
                        pixels: Arc::clone(pixels),
                    })
                })
                .collect(),
            pointer: self.pointer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Owner = Owner {
        pid: 1,
        uid: 10_000,
    };
    const B: Owner = Owner {
        pid: 2,
        uid: 10_001,
    };

    fn window(manager: &mut Manager, owner: Owner, x: u32) -> u32 {
        let at = Placement {
            x,
            y: 0,
            width: 60,
            height: 100,
        };
        let id = manager.create(owner, at).unwrap();
        manager.commit(owner, id, vec![0; 60 * 100 * 4]).unwrap();
        id
    }

    fn click(manager: &mut Manager, x: u32) {
        let x = (x * u32::from(u16::MAX) / 99) as u16;
        manager.input(InputEvent::Pointer { x, y: 0 });
        for value in [1, 0] {
            manager.input(InputEvent::Key {
                code: BUTTON,
                value,
            });
        }
    }

    fn drain(manager: &mut Manager, owner: Owner) -> Vec<Event> {
        std::iter::from_fn(|| manager.next_event(owner)).collect()
    }

    fn key(manager: &mut Manager) {
        manager.input(InputEvent::Key { code: 30, value: 1 });
    }

    #[test]
    fn clicks_and_keys_reach_only_the_topmost_and_focused_surface() {
        let mut m = Manager::new(100, 100, 0);
        let a = window(&mut m, A, 0);
        let b = window(&mut m, B, 40);

        // In the overlap, the later surface is on top.
        click(&mut m, 50);
        assert!(drain(&mut m, A).is_empty());
        assert_eq!(drain(&mut m, B).len(), 3);

        // Clicking the other raises it, so the overlap is now its.
        click(&mut m, 10);
        click(&mut m, 50);
        let to_a = drain(&mut m, A);
        assert_eq!(
            to_a[0],
            Event::Focus {
                surface: a,
                focused: true
            }
        );
        let press = Event::Button {
            surface: a,
            x: 50,
            y: 0,
            pressed: true,
        };
        assert!(to_a.contains(&press));
        assert_eq!(
            drain(&mut m, B),
            [Event::Focus {
                surface: b,
                focused: false
            }]
        );

        key(&mut m);
        assert_eq!(drain(&mut m, A).len(), 1);
        assert!(drain(&mut m, B).is_empty());
    }

    #[test]
    fn surfaces_belong_to_their_creator_and_die_with_it() {
        let mut m = Manager::new(100, 100, 0);
        let a = window(&mut m, A, 0);
        assert!(m.commit(B, a, vec![0; 60 * 100 * 4]).is_err());
        assert!(m.destroy(B, a).is_err());
        assert!(m.commit(A, a, vec![0; 4]).is_err());

        click(&mut m, 10);
        assert!(m.retain_clients(|owner| owner != A));
        assert!(m.frame().layers.is_empty());
        key(&mut m);
        assert!(drain(&mut m, A).is_empty());
    }

    #[test]
    fn sizes_and_counts_are_limited() {
        let mut m = Manager::new(100, 100, 0);
        let at = |width| Placement {
            x: 0,
            y: 0,
            width,
            height: 1,
        };
        assert!(m.create(A, at(101)).is_err());
        assert!(m.create(A, at(0)).is_err());
        for _ in 0..SURFACES_PER_USER {
            m.create(A, at(1)).unwrap();
        }
        assert!(m.create(A, at(1)).is_err());
        assert!(m.create(B, at(1)).is_ok());
    }

    #[test]
    fn the_home_surface_stays_at_the_bottom() {
        let mut m = Manager::new(100, 100, 0).with_home(B.uid);
        let a = window(&mut m, A, 0);
        // Created later, and then clicked: still beneath.
        window(&mut m, B, 40);
        click(&mut m, 90);
        drain(&mut m, B);
        click(&mut m, 50);
        assert!(
            drain(&mut m, B)
                .iter()
                .all(|e| matches!(e, Event::Focus { .. }))
        );
        assert!(drain(&mut m, A).contains(&Event::Focus {
            surface: a,
            focused: true
        }));
    }
}
