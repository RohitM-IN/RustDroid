//! Running an application written with the design system: the host looks after scrolling, what
//! is typed into, the keyboard and back, so that the application only changes its state.

mod app;
mod drag;
mod gestures;
mod keys;
mod motion;
mod pictures;
mod touch;
mod typing;

pub use app::App;

use self::motion::Motion;
use self::pictures::Pictures;
use crate::Device;
use crate::Keys;
use crate::Rect;
use crate::Screen;
use crate::Typed;
use crate::design::Block;
use crate::design::Gesture;
use crate::design::Id;
use crate::design::Layout;
use crate::design::Page;
use crate::design::Ruler;
use std::time::Duration;

#[derive(Clone, PartialEq)]
struct Host<A: App> {
    pictures: Pictures,
    app: A,
    scroll: u32,
    /// How far the boxes within the page are scrolled.
    boxes: Vec<(Id, u32)>,
    /// How far the side panel is scrolled.
    menu: u32,
    /// The symbol button whose name is showing, until the next touch.
    tip: Option<Id>,
    /// Where the finger that is down has been taken.
    pull: drag::Pull,
    /// The row being dragged into order by its handle, and where the finger is.
    moving: Option<(usize, i32)>,
    /// What is selected, and of what.
    picked: Option<(Id, usize, usize)>,
    /// The end of the selection that stays while a finger drags the other.
    stretching: Option<usize>,
    /// What was chosen to be typed into.
    focus: Option<Id>,
    /// Where the cursor was put, and in what. Elsewhere it is at the end.
    caret: Option<(Id, usize)>,
    /// What tells the page showing from another, so that another starts at its top.
    showing: (String, usize),
    /// The pages with a way back that lie over others, and how far down each of those was.
    beneath: Vec<((String, usize), u32)>,
    /// The slider a finger has hold of.
    sliding: Option<usize>,
    /// Where a finger that has hold of a drawing was last.
    tracing: Option<(i32, i32)>,
    /// Where a finger is that has not yet moved or lifted.
    finger: Option<(i32, i32)>,
    /// Where the last touch landed, and how far down the page was then.
    from: (i32, i32, u32),
    motion: Motion,
    /// The first page is there already, and does not come in.
    shown: bool,
}

fn spins<M>(page: &Page<M>) -> bool {
    page.refresh.as_ref().is_some_and(|(busy, _)| *busy)
        || page.tree.walk().any(|n| matches!(n.block, Block::Spinner))
}

/// Whether there is a picture that fingers move about.
fn has_viewer<M>(page: &Page<M>) -> bool {
    !page.dialog_is_up()
        && page
            .tree
            .walk()
            .any(|n| matches!(n.block, Block::Viewer(_)))
}

impl<A: App> Host<A> {
    fn new(app: A) -> Self {
        Self {
            app,
            pictures: Pictures::default(),
            scroll: 0,
            boxes: Vec::new(),
            menu: 0,
            pull: Default::default(),
            moving: None,
            picked: None,
            stretching: None,
            focus: None,
            tip: None,
            caret: None,
            showing: Default::default(),
            beneath: Vec::new(),
            sliding: None,
            tracing: None,
            finger: None,
            from: (0, 0, 0),
            motion: Motion::default(),
            shown: false,
        }
    }

    fn lay<'a>(&self, page: &'a Page<A::Msg>) -> Layout<'a, A::Msg> {
        self.lay_in(page, crate::area())
    }

    fn lay_in<'a>(&self, page: &'a Page<A::Msg>, area: Rect) -> Layout<'a, A::Msg> {
        let keyboard = self.focused(page).map_or(0, |_| rd_ui::keyboard::height());
        let fonts = crate::fonts();
        let ruler = Ruler {
            fonts: &fonts,
            look: rd_ui::theme::look(),
        };
        Layout::new(page, &ruler, area, self.scroll, keyboard)
            .scrolled(&self.boxes)
            .opened(self.motion.panel().max(self.drawn_out(page)), self.menu)
    }

    /// Starts another page at its top, with nothing chosen to type into.
    fn follow(&mut self) {
        let page = self.app.page();
        // A key says so by itself: the title may change on the same page, as with a count.
        let name = if page.key.is_empty() {
            page.title
        } else {
            page.key
        };
        let showing = (name, page.tab);
        if showing != self.showing {
            // Another tab is the same place, so it does not come in.
            if self.shown && showing.0 != self.showing.0 {
                self.motion.enter();
            }
            // Coming back to a page finds it where it was left.
            let left = self.beneath.iter().rposition(|(of, _)| *of == showing);
            let scroll = match left {
                Some(at) => {
                    let scroll = self.beneath[at].1;
                    self.beneath.truncate(at);
                    scroll
                }
                None => {
                    if page.back.is_some() && self.shown {
                        let under = (std::mem::take(&mut self.showing), self.scroll);
                        self.beneath.push(under);
                    } else {
                        self.beneath.clear();
                    }
                    0
                }
            };
            (self.showing, self.scroll, self.focus) = (showing, scroll, None);
            self.boxes.clear();
            self.caret = None;
            self.picked = None;
            self.tip = None;
            self.finger = None;
        }
        self.shown = true;
    }

    fn send(&mut self, message: A::Msg, device: &mut Device) {
        self.app.update(message, device);
        self.follow();
        // A dialog gone takes its cursor with it.
        if !self.app.page().dialog_is_up() {
            self.caret = self.caret.filter(|(of, _)| *of != Id::DIALOG);
        }
    }
}

impl<A: App> crate::App for Host<A> {
    fn draw(&self, screen: &mut Screen) {
        let page = self.app.page();
        let mut cache = self.pictures.0.borrow_mut();
        let mut area = crate::area();
        let offset = self.motion.offset(area.width);
        if offset > 0 {
            // What the page has not reached yet.
            screen.canvas.fill(area, screen.theme.bottom);
            area.x += offset;
        }
        let focus = self.focused(&page);
        let caret = focus.and_then(|at| self.caret_in(&page, at));
        let layout = self
            .lay_in(&page, area)
            .turned(self.motion.turn)
            .cursor(caret)
            .picking(focus.and_then(|at| self.picked_in(&page, at)))
            .tipped(self.tip.and_then(|id| page.tree.position(id)));
        let pressed = self.finger.and_then(|(x, y)| layout.touched(x, y));
        layout.draw(screen, focus, pressed, &mut cache);
        self.follow_finger(screen, &layout, &page);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        self.on_tap(x, y, device);
    }

    fn hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
        self.on_hold(x, y, device)
    }

    fn grab(&mut self, x: i32, y: i32) -> bool {
        self.on_grab(x, y)
    }

    fn slide(&mut self, x: i32, y: i32, device: &mut Device) {
        self.on_slide(x, y, device);
    }

    fn release(&mut self, x: i32, y: i32, device: &mut Device) {
        self.on_release(x, y, device);
    }

    fn pinches(&self) -> bool {
        has_viewer(&self.app.page())
    }

    fn pinch(&mut self, scale: f32, x: i32, y: i32) {
        self.gesture(Gesture::Pinch(scale, x, y));
    }

    fn drag_across(&mut self, dx: i32) {
        if self.pull.held {
            self.pull.across += dx;
        }
        self.gesture(Gesture::Pan(dx, 0));
    }

    fn swiped(&mut self, dx: i32, dy: i32) {
        self.on_swipe(dx, dy);
    }

    fn drag(&mut self, dy: i32) {
        self.on_drag(dy);
    }

    fn back(&mut self) -> bool {
        if self.motion.is_open() {
            self.motion.open(false);
            return true;
        }
        let page = self.app.page();
        let back = match page.dialog {
            Some(dialog) => Some(dialog.dismiss.unwrap_or(dialog.cancel.1)),
            None => page.lowered.or(page.back),
        };
        let went = back.is_some();
        if let Some(message) = back {
            self.send(message, &mut Device);
        }
        went
    }

    fn keyboard(&self) -> bool {
        self.focused(&self.app.page()).is_some()
    }

    fn keys(&self) -> Keys {
        self.shown_keys()
    }

    fn typed(&mut self, typed: Typed, device: &mut Device) {
        let page = self.app.page();
        let message = self
            .focused(&page)
            .and_then(|at| self.key(&page, at, typed));
        if let Some(message) = message {
            self.send(message, device);
        }
    }

    fn copy(&self) -> Option<String> {
        self.copied()
    }

    fn multiline(&self) -> bool {
        self.takes_lines()
    }

    fn start(&mut self, device: &mut Device) {
        self.app.start(device);
        self.follow();
    }

    /// How far down the page is, then what the application keeps.
    fn save(&self) -> Option<Vec<u8>> {
        let mut kept = self.scroll.to_le_bytes().to_vec();
        kept.extend(self.app.save()?);
        Some(kept)
    }

    fn restore(&mut self, saved: &[u8]) {
        let Some((scroll, rest)) = saved.split_first_chunk() else {
            return;
        };
        self.app.restore(rest);
        self.follow();
        self.scroll = u32::from_le_bytes(*scroll);
    }

    fn every(&self) -> Option<Duration> {
        // A row held at the edge scrolls the page as long as it stays there.
        let edge = (self.edge() != 0).then_some(Duration::from_millis(16));
        let moving = self.motion.every(spins(&self.app.page())).or(edge);
        [moving, self.app.every()].into_iter().flatten().min()
    }

    fn update(&mut self, device: &mut Device) {
        self.motion.step(spins(&self.app.page()));
        self.edge_scroll();
        self.app.tick(device);
        self.follow();
    }

    fn visibility(&mut self, visible: bool, device: &mut Device) {
        self.app.visibility(visible, device);
    }
}

/// Shows the application until the system ends it.
pub fn run(app: impl App) -> ! {
    crate::run(Host::new(app))
}
