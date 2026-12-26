//! Window management: surfaces, stacking, focus and input routing. No I/O, so it can be tested.

use rd_hal::{Frame, InputEvent, Layer, POINTER_SIZE};
use rd_interfaces::ids;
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
/// Applications get fewer each, and together leave room for the system.
const SURFACES_PER_APP: usize = 2;
const APP_SURFACES: usize = 12;
/// A client that does not collect events loses the oldest.
const QUEUE: usize = 64;
/// With this many waiting, a client has fallen behind and intermediate positions are dropped.
const BACKLOG: usize = 16;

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
    /// Surfaces of this user stay above all others.
    bar: Option<u32>,
    /// Surfaces of this user stay above every application.
    dialog: Option<u32>,
    /// Whether applications are shown only while in the foreground.
    managed: bool,
    foreground: Option<u32>,
    /// Areas of the screen changed since the last frame.
    damage: Vec<Placement>,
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
            bar: None,
            dialog: None,
            managed: false,
            foreground: None,
            damage: vec![Placement {
                x: 0,
                y: 0,
                width,
                height,
            }],
        }
    }

    /// Keeps the surfaces of the launcher's user at the bottom.
    pub fn with_home(mut self, uid: u32) -> Self {
        self.home = Some(uid);
        self
    }

    /// Keeps the surfaces of the system bar's user on top.
    pub fn with_bar(mut self, uid: u32) -> Self {
        self.bar = Some(uid);
        self
    }

    /// Keeps the surfaces of the system dialog's user above applications.
    pub fn with_dialog(mut self, uid: u32) -> Self {
        self.dialog = Some(uid);
        self
    }

    /// Hides applications, and settings, unless the foreground belongs to them.
    pub fn with_apps(mut self) -> Self {
        self.managed = true;
        self
    }

    fn shown(&self, uid: u32) -> bool {
        let application = uid >= ids::FIRST_APP || uid == ids::SETTINGS;
        !self.managed || !application || self.foreground == Some(uid)
    }

    /// Home at the bottom, then others, the foreground application, the dialog and the bar.
    fn restack(&mut self) {
        let (home, bar, dialog, foreground) = (self.home, self.bar, self.dialog, self.foreground);
        self.surfaces.sort_by_key(|s| match Some(s.owner.uid) {
            uid if uid == home => 0,
            uid if uid == bar => 4,
            uid if uid == dialog => 3,
            uid if uid == foreground => 2,
            _ => 1,
        });
    }

    /// Returns whether the screen changed.
    pub fn set_foreground(&mut self, uid: Option<u32>) -> bool {
        if self.foreground == uid {
            return false;
        }
        let before: Vec<_> = self
            .surfaces
            .iter()
            .map(|s| (s.id, self.shown(s.owner.uid)))
            .collect();
        self.foreground = uid;
        let changed: Vec<_> = before
            .into_iter()
            .filter_map(|(id, was)| {
                let s = self.surfaces.iter().find(|s| s.id == id)?;
                let visible = self.shown(s.owner.uid);
                (visible != was).then_some((id, visible, s.at))
            })
            .collect();
        for &(surface, visible, at) in &changed {
            self.damage.push(at);
            if !visible {
                self.focus = self.focus.filter(|&f| f != surface);
                self.grab = self.grab.filter(|&g| g != surface);
            }
            self.send(surface, Event::Visible { surface, visible });
        }
        self.restack();
        !changed.is_empty()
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
        let app = !ids::is_system(owner.uid);
        let limit = if app {
            SURFACES_PER_APP
        } else {
            SURFACES_PER_USER
        };
        let apps_full = app
            && self
                .surfaces
                .iter()
                .filter(|s| !ids::is_system(s.owner.uid))
                .count()
                >= APP_SURFACES;
        if held.count() >= limit || self.surfaces.len() >= SURFACES || apps_full {
            return Err(CallError::Failed("too many surfaces".into()));
        }
        self.last_id += 1;
        let surface = Surface {
            id: self.last_id,
            owner,
            at,
            pixels: None,
        };
        self.surfaces.push(surface);
        self.restack();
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

    /// Replaces an area of a surface. `pixels` are the rows of that area alone.
    pub fn commit(
        &mut self,
        owner: Owner,
        id: u32,
        area: Placement,
        pixels: Vec<u8>,
    ) -> Result<(), CallError> {
        let surface = self.owned(owner, id)?;
        let at = surface.at;
        let whole = Placement { x: 0, y: 0, ..at };
        let length = u64::from(area.width) * u64::from(area.height) * 4;
        if area.intersect(&whole) != Some(area) || pixels.len() as u64 != length {
            return Err(CallError::InvalidArguments);
        }
        if area == whole {
            surface.pixels = Some(Arc::new(pixels));
        } else {
            // The first commit must be of the whole surface.
            let Some(current) = surface.pixels.as_mut() else {
                return Err(CallError::InvalidArguments);
            };
            // Copies only if the frame being drawn still holds the old pixels.
            let current = Arc::make_mut(current);
            let row = area.width as usize * 4;
            for (y, line) in (area.y..).zip(pixels.chunks_exact(row)) {
                let start = (y as usize * at.width as usize + area.x as usize) * 4;
                current[start..start + row].copy_from_slice(line);
            }
        }
        self.damage.push(Placement {
            x: at.x.saturating_add(area.x),
            y: at.y.saturating_add(area.y),
            ..area
        });
        Ok(())
    }

    pub fn destroy(&mut self, owner: Owner, id: u32) -> Result<(), CallError> {
        self.owned(owner, id)?;
        self.remove(|s| s.id == id);
        Ok(())
    }

    fn remove(&mut self, gone: impl Fn(&Surface) -> bool) -> bool {
        let before = self.surfaces.len();
        let uncovered = self.surfaces.iter().filter(|s| gone(s)).map(|s| s.at);
        self.damage.extend(uncovered);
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

    /// Takes every waiting event.
    pub fn take_events(&mut self, owner: Owner) -> Vec<Event> {
        let queue = self.events.get_mut(&owner);
        queue.map_or_else(Vec::new, |q| q.drain(..).collect())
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
                    && self.shown(s.owner.uid)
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

    fn damage_pointer(&mut self) {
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
    fn drag(&mut self) {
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

    /// Routes input. Returns whether the screen changed.
    pub fn input(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::Pointer { x, y } => {
                self.damage_pointer();
                self.pointer = Some((x, y));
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

    /// Everything on screen now, and what changed since the last call. Cheap: pixels are
    /// shared, not copied.
    pub fn frame(&mut self) -> Frame {
        Frame {
            damage: std::mem::take(&mut self.damage),
            background: self.background,
            layers: self
                .surfaces
                .iter()
                .filter(|s| self.shown(s.owner.uid))
                .filter_map(|s| {
                    s.pixels.as_ref().map(|pixels| Layer {
                        x: s.at.x,
                        y: s.at.y,
                        width: s.at.width,
                        height: s.at.height,
                        pixels: Arc::clone(pixels),
                        // Only the system's dialog may be seen through: an application
                        // could otherwise pass its own picture off as part of another.
                        blend: Some(s.owner.uid) == self.dialog,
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
        manager
            .commit(owner, id, area(0, 0, 60, 100), vec![0; 60 * 100 * 4])
            .unwrap();
        id
    }

    fn area(x: u32, y: u32, width: u32, height: u32) -> Placement {
        Placement {
            x,
            y,
            width,
            height,
        }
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
        manager.take_events(owner)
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
        let all = area(0, 0, 60, 100);
        assert!(m.commit(B, a, all, vec![0; 60 * 100 * 4]).is_err());
        assert!(m.destroy(B, a).is_err());
        assert!(m.commit(A, a, all, vec![0; 4]).is_err());
        assert!(m.commit(A, a, area(59, 0, 2, 1), vec![0; 8]).is_err());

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
        for _ in 0..SURFACES_PER_APP {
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

    #[test]
    fn only_changed_areas_are_damaged() {
        let mut m = Manager::new(100, 100, 0);
        let a = window(&mut m, A, 10);
        m.frame();
        assert!(m.frame().damage.is_empty());

        m.commit(A, a, area(5, 6, 2, 1), vec![9; 8]).unwrap();
        let frame = m.frame();
        assert_eq!(frame.damage, [area(15, 6, 2, 1)]);
        let row = (6 * 60 + 5) * 4;
        assert_eq!(
            frame.layers[0].pixels[row..row + 9],
            [9, 9, 9, 9, 9, 9, 9, 9, 0]
        );

        m.destroy(A, a).unwrap();
        assert_eq!(m.frame().damage, [area(10, 0, 60, 100)]);
    }

    #[test]
    fn dragging_reports_positions_and_bounds_the_backlog() {
        let mut m = Manager::new(100, 100, 0);
        let a = window(&mut m, A, 0);
        let to = |x: u32| InputEvent::Pointer {
            x: (x * u32::from(u16::MAX) / 99) as u16,
            y: 0,
        };
        m.input(to(10));
        m.input(InputEvent::Key {
            code: BUTTON,
            value: 1,
        });
        drain(&mut m, A);
        let motion = |x| Event::Motion {
            surface: a,
            x,
            y: 0,
        };
        m.input(to(20));
        m.input(to(80));
        assert_eq!(drain(&mut m, A), [motion(20), motion(80)]);

        for x in 0..50 {
            m.input(to(x));
        }
        let waiting = drain(&mut m, A);
        assert_eq!(waiting.len(), BACKLOG);
        assert_eq!(waiting.last(), Some(&motion(49)));
    }

    #[test]
    fn applications_cannot_take_every_surface() {
        let mut m = Manager::new(100, 100, 0);
        let one = area(0, 0, 1, 1);
        let app = |n: u32| Owner {
            pid: 1,
            uid: ids::FIRST_APP + n,
        };
        for n in 0..APP_SURFACES as u32 {
            m.create(app(n), one).unwrap();
        }
        assert!(m.create(app(99), one).is_err());
        let system = Owner {
            pid: 2,
            uid: ids::SETTINGS,
        };
        assert!(m.create(system, one).is_ok());
    }

    #[test]
    fn only_the_foreground_application_is_seen_and_the_bar_stays_on_top() {
        let system = |uid| Owner { pid: 9, uid };
        let bar = system(ids::BAR);
        let mut m = Manager::new(100, 100, 0).with_bar(ids::BAR).with_apps();
        let low = window(&mut m, bar, 0);
        let a = window(&mut m, A, 0);
        window(&mut m, B, 0);
        assert_eq!(m.frame().layers.len(), 1);

        assert!(m.set_foreground(Some(A.uid)));
        assert_eq!(m.frame().layers.len(), 2);
        assert_eq!(
            drain(&mut m, A),
            [Event::Visible {
                surface: a,
                visible: true
            }]
        );
        // The bar was created first, and still gets the click.
        click(&mut m, 10);
        assert!(drain(&mut m, A).is_empty());
        assert!(
            drain(&mut m, bar)
                .iter()
                .any(|e| matches!(e, Event::Button { surface, .. } if *surface == low))
        );

        assert!(m.set_foreground(None));
        assert_eq!(m.frame().layers.len(), 1);
    }

    #[test]
    fn only_the_dialog_is_blended() {
        let dialog = Owner {
            pid: 9,
            uid: ids::DIALOG,
        };
        let mut m = Manager::new(100, 100, 0).with_dialog(ids::DIALOG);
        window(&mut m, dialog, 0);
        window(&mut m, A, 0);
        let blended: Vec<_> = m.frame().layers.iter().map(|l| l.blend).collect();
        assert_eq!(blended, [false, true]);
    }

    #[test]
    fn the_dialog_covers_the_application_that_asked() {
        let dialog = Owner {
            pid: 9,
            uid: ids::DIALOG,
        };
        let mut m = Manager::new(100, 100, 0)
            .with_dialog(ids::DIALOG)
            .with_apps();
        let asking = window(&mut m, dialog, 0);
        window(&mut m, A, 0);
        m.set_foreground(Some(A.uid));
        drain(&mut m, A);
        click(&mut m, 10);
        assert!(drain(&mut m, A).is_empty());
        assert!(
            drain(&mut m, dialog)
                .iter()
                .any(|e| matches!(e, Event::Button { surface, .. } if *surface == asking))
        );
    }
}
