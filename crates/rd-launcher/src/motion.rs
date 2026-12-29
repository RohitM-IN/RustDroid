//! What a finger does to the home screen: turning pages, pulling the drawer up and down and
//! scrolling it. No drawing, so it can be tested.

use rd_interfaces::device::sizedf;
use rd_ui::screen_size;
use rd_ui::scroll::Fling;

/// A finger that has moved less than this is still tapping.
fn slop() -> f32 {
    sizedf(16.0)
}
/// Pixels a second that count as a flick.
fn flick() -> f32 {
    sizedf(600.0)
}
/// Seconds to settle.
const SETTLE: f32 = 0.22;
/// How far the drawer travels.
fn travel() -> f32 {
    (screen_size().1 - crate::layout::drawer_top()) as f32
}

#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    spent: f32,
}

impl Tween {
    fn new(from: f32, to: f32) -> Self {
        Self {
            from,
            to,
            spent: 0.0,
        }
    }

    /// The value after `seconds` more, and whether it has arrived.
    fn step(&mut self, seconds: f32) -> (f32, bool) {
        self.spent += seconds;
        let t = (self.spent / SETTLE).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        (self.from + (self.to - self.from) * eased, t >= 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    None,
    Undecided,
    Page,
    Drawer { from: f32 },
    Scroll { from: f32 },
}

#[derive(Debug)]
pub struct Motion {
    pub page: usize,
    pub pages: usize,
    /// How far the page is dragged sideways.
    pub slide: f32,
    /// 0 closed, 1 open.
    pub drawer: f32,
    pub scroll: f32,
    /// How far the drawer's grid can scroll.
    pub most: f32,
    drag: Drag,
    start: (f32, f32),
    last: (f32, f32, f32),
    velocity: (f32, f32),
    slide_to: Option<Tween>,
    drawer_to: Option<Tween>,
    fling: Option<Fling>,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    pub fn new() -> Self {
        Self {
            page: 0,
            pages: 1,
            slide: 0.0,
            drawer: 0.0,
            scroll: 0.0,
            most: 0.0,
            drag: Drag::None,
            start: (0.0, 0.0),
            last: (0.0, 0.0, 0.0),
            velocity: (0.0, 0.0),
            slide_to: None,
            drawer_to: None,
            fling: None,
        }
    }

    pub fn open(&self) -> bool {
        self.drawer >= 1.0
    }

    pub fn touching(&self) -> bool {
        self.drag != Drag::None
    }

    pub fn animating(&self) -> bool {
        self.slide_to.is_some() || self.drawer_to.is_some() || self.fling.is_some()
    }

    /// `time` is in seconds from any fixed moment.
    pub fn press(&mut self, x: i32, y: i32, time: f32) {
        // Catching something that moves is not a tap on it.
        let moving = self.animating();
        self.slide_to = None;
        self.drawer_to = None;
        self.fling = None;
        self.start = (x as f32, y as f32);
        self.last = (x as f32, y as f32, time);
        self.velocity = (0.0, 0.0);
        self.drag = Drag::Undecided;
        if moving {
            self.start.0 += slop() * 2.0;
            self.motion(x, y, time);
        }
    }

    pub fn motion(&mut self, x: i32, y: i32, time: f32) {
        if self.drag == Drag::None {
            return;
        }
        let (x, y) = (x as f32, y as f32);
        let elapsed = time - self.last.2;
        if elapsed > 0.0 {
            self.velocity = ((x - self.last.0) / elapsed, (y - self.last.1) / elapsed);
            self.last = (x, y, time);
        }
        let (dx, dy) = (x - self.start.0, y - self.start.1);
        if self.drag == Drag::Undecided && dx.hypot(dy) > slop() {
            self.drag = if self.drawer > 0.0 {
                if self.drawer < 1.0 || (dy > 0.0 && self.scroll <= 0.0) {
                    Drag::Drawer { from: self.drawer }
                } else {
                    Drag::Scroll { from: self.scroll }
                }
            } else if dy.abs() > dx.abs() {
                Drag::Drawer { from: 0.0 }
            } else {
                Drag::Page
            };
        }
        match self.drag {
            Drag::Page => {
                let past =
                    (dx > 0.0 && self.page == 0) || (dx < 0.0 && self.page + 1 >= self.pages);
                self.slide = if past { dx / 4.0 } else { dx };
            }
            Drag::Drawer { from } => self.drawer = (from - dy / travel()).clamp(0.0, 1.0),
            Drag::Scroll { from } => self.scroll = (from - dy).clamp(0.0, self.most),
            Drag::None | Drag::Undecided => {}
        }
    }

    /// Lets go. Returns whether it was a tap.
    pub fn release(&mut self, x: i32, y: i32, time: f32) -> bool {
        // A finger that rested before lifting is not flicking.
        if time - self.last.2 > 0.1 {
            self.velocity = (0.0, 0.0);
        }
        self.motion(x, y, time);
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        let (across, down) = self.velocity;
        match drag {
            Drag::None => return false,
            Drag::Undecided => return true,
            Drag::Page => {
                let width = screen_size().0 as f32;
                let turn = self.slide.abs() > width / 4.0 || across.abs() > flick();
                if turn && self.slide < 0.0 && self.page + 1 < self.pages {
                    self.page += 1;
                    self.slide += width;
                } else if turn && self.slide > 0.0 && self.page > 0 {
                    self.page -= 1;
                    self.slide -= width;
                }
                self.slide_to = Some(Tween::new(self.slide, 0.0));
            }
            Drag::Drawer { from } => {
                let open = if down.abs() > flick() {
                    down < 0.0
                } else if from > 0.5 {
                    self.drawer > 0.8
                } else {
                    self.drawer > 0.2
                };
                self.settle(open);
            }
            Drag::Scroll { .. } => self.fling = Fling::start(self.scroll as u32, -down),
        }
        false
    }

    /// Opens or closes the drawer.
    pub fn settle(&mut self, open: bool) {
        self.drawer_to = Some(Tween::new(self.drawer, f32::from(u8::from(open))));
    }

    /// Closes it at once, for when nobody is looking.
    pub fn reset(&mut self) {
        self.drawer = 0.0;
        self.scroll = 0.0;
        self.slide = 0.0;
        self.drag = Drag::None;
        self.slide_to = None;
        self.drawer_to = None;
        self.fling = None;
    }

    pub fn step(&mut self, seconds: f32) {
        if let Some(tween) = &mut self.slide_to {
            let (value, done) = tween.step(seconds);
            self.slide = value;
            if done {
                self.slide_to = None;
            }
        }
        if let Some(tween) = &mut self.drawer_to {
            let (value, done) = tween.step(seconds);
            self.drawer = value;
            if done {
                self.drawer_to = None;
                if value <= 0.0 {
                    self.scroll = 0.0;
                }
            }
        }
        if let Some(fling) = &mut self.fling {
            let (at, moving) = fling.step(seconds, self.most as u32);
            self.scroll = at as f32;
            if !moving {
                self.fling = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swipe(motion: &mut Motion, from: (i32, i32), to: (i32, i32)) -> bool {
        motion.press(from.0, from.1, 0.0);
        motion.motion(to.0, to.1, 0.1);
        let tap = motion.release(to.0, to.1, 0.12);
        for _ in 0..100 {
            motion.step(0.016);
        }
        tap
    }

    #[test]
    fn a_still_finger_taps_and_a_moving_one_does_not() {
        let mut motion = Motion::new();
        assert!(swipe(&mut motion, (100, 500), (105, 505)));
        assert!(!swipe(&mut motion, (100, 900), (100, 300)));
        assert!(motion.open());
    }

    #[test]
    fn swiping_turns_pages_and_stops_at_the_ends() {
        let mut motion = Motion::new();
        motion.pages = 2;
        swipe(&mut motion, (600, 500), (100, 500));
        assert_eq!((motion.page, motion.slide), (1, 0.0));
        swipe(&mut motion, (600, 500), (100, 500));
        assert_eq!(motion.page, 1);
        swipe(&mut motion, (100, 500), (600, 500));
        assert_eq!(motion.page, 0);
    }

    #[test]
    fn the_drawer_scrolls_before_it_closes() {
        let mut motion = Motion::new();
        motion.most = 500.0;
        swipe(&mut motion, (300, 900), (300, 300));
        swipe(&mut motion, (300, 900), (300, 700));
        assert!(motion.open() && motion.scroll >= 200.0);
        motion.scroll = 0.0;
        swipe(&mut motion, (300, 400), (300, 1000));
        assert_eq!(motion.drawer, 0.0);
    }
}
