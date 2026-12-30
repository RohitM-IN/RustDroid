//! Running an application written with the design system: the host looks after scrolling, what
//! is typed into, the keyboard and back, so that the application only changes its state.

mod app;
mod drag;
mod motion;
mod pictures;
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
use crate::design::Hit;
use crate::design::Id;
use crate::design::Layout;
use crate::design::Page;
use crate::design::Ruler;
use crate::design::edit;
use crate::design::layout::PAGE;
use rd_ui::skin::Look;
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
    /// The slider a finger has hold of.
    sliding: Option<usize>,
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
    fn lay<'a>(&self, page: &'a Page<A::Msg>) -> Layout<'a, A::Msg> {
        self.lay_in(page, crate::area())
    }

    fn lay_in<'a>(&self, page: &'a Page<A::Msg>, area: Rect) -> Layout<'a, A::Msg> {
        let keyboard = self.focused(page).map_or(0, |_| rd_ui::keyboard::height());
        let fonts = crate::fonts();
        let ruler = Ruler {
            fonts: &fonts,
            look: Look::default(),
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
            (self.showing, self.scroll, self.focus) = (showing, 0, None);
            self.boxes.clear();
            self.caret = None;
            self.picked = None;
            self.tip = None;
            self.finger = None;
        }
        self.shown = true;
    }

    /// `true` if the page shows a picture that took it.
    fn gesture(&mut self, gesture: Gesture) -> bool {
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

    fn hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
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

    fn grab(&mut self, x: i32, y: i32) -> bool {
        let page = self.app.page();
        let layout = self.lay(&page);
        self.sliding = layout.slider_at(x, y);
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

    fn slide(&mut self, x: i32, y: i32, device: &mut Device) {
        if let Some(fixed) = self.stretching {
            self.stretch(fixed, x, y);
        }
        if let Some((_, to)) = &mut self.moving {
            *to = y;
        }
        let page = self.app.page();
        let message = self.sliding.and_then(|at| self.lay(&page).slide(at, x));
        if let Some(message) = message {
            self.send(message, device);
        }
    }

    fn release(&mut self, x: i32, y: i32, device: &mut Device) {
        self.motion.press(false);
        crate::App::slide(self, x, y, device);
        self.sliding = None;
        self.stretching = None;
        if let Some((at, y)) = self.moving.take() {
            let page = self.app.page();
            if let Some(message) = self.lay(&page).dropped(at, y) {
                self.send(message, device);
            }
        }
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
        self.motion.press(false);
        self.finger = None;
        let drawn = self.drawn_out(&self.app.page());
        let refresh = self.let_go(&self.app.page());
        self.pull = Default::default();
        if let Some(message) = refresh {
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

    fn drag(&mut self, dy: i32) {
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
        let message = gesture.or_else(|| layout.dragged(dy));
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
        let page = self.app.page();
        let node = self.focused(&page).and_then(|at| page.tree.get(at));
        match node.map(|n| &n.block) {
            Some(Block::Input { keys, .. }) => *keys,
            _ => Keys::Text,
        }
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
        let page = self.app.page();
        let at = self.focused(&page)?;
        if at == PAGE {
            return None;
        }
        let (value, secret, _) = typing::text_of(&page, at)?;
        if secret {
            return None;
        }
        Some(match self.picked_in(&page, at) {
            Some((from, to)) => {
                let (from, to) = (edit::boundary(value, from), edit::boundary(value, to));
                value[from..to].to_owned()
            }
            None => value.to_owned(),
        })
    }

    fn multiline(&self) -> bool {
        let page = self.app.page();
        let at = self.focused(&page);
        at.is_some_and(|at| {
            matches!(
                page.tree.get(at).map(|n| &n.block),
                Some(Block::Editor { .. })
            ) || (at == PAGE && page.keys.as_ref().is_some_and(|keys| keys.multiline))
        })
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
    crate::run(Host {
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
        sliding: None,
        finger: None,
        from: (0, 0, 0),
        motion: Motion::default(),
        shown: false,
    })
}
