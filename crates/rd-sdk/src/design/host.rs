//! Running an application written with the design system: the host looks after scrolling, what
//! is typed into, the keyboard and back, so that the application only changes its state.

use super::{Block, Cache, Hit, Layout, Page};
use crate::{Device, Screen, Typed};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// An application: its state, the page that shows it and what a message does to it.
pub trait App: Clone + PartialEq {
    type Msg: Clone;

    fn page(&self) -> Page<Self::Msg>;

    /// Something was chosen or typed.
    fn update(&mut self, message: Self::Msg, device: &mut Device);

    /// Called once, before the first page: the place to read what was saved.
    fn start(&mut self, _device: &mut Device) {}

    /// Where the user is, as the application leaves the screen. See [`crate::App::save`].
    fn save(&self) -> Option<Vec<u8>> {
        None
    }

    fn restore(&mut self, _saved: &[u8]) {}

    /// Called after input, and about once a second otherwise, while on screen.
    fn tick(&mut self, _device: &mut Device) {}

    /// How often [`App::tick`] is wanted, for what moves by itself.
    fn every(&self) -> Option<Duration> {
        None
    }

    /// The application came on screen, or is leaving it.
    fn visibility(&mut self, _visible: bool, _device: &mut Device) {}
}

/// Pictures kept from one frame to the next. They are no part of the application's state, so they
/// never make two states differ.
#[derive(Clone, Default)]
struct Pictures(Rc<RefCell<Cache>>);

impl PartialEq for Pictures {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, PartialEq)]
struct Host<A: App> {
    pictures: Pictures,
    app: A,
    scroll: u32,
    /// The block chosen to be typed into.
    focus: Option<usize>,
    /// The title and tab of the page showing, so that another starts at its top.
    showing: (String, usize),
}

fn typed_into<M>(page: &Page<M>, at: usize) -> Option<fn(Typed) -> M> {
    match page.blocks.get(at)? {
        Block::Input { typed, .. } | Block::Editor { typed, .. } => Some(*typed),
        _ => None,
    }
}

impl<A: App> Host<A> {
    /// The block being typed into: the one chosen, or else an editor, which asks for it.
    fn focused(&self, page: &Page<A::Msg>) -> Option<usize> {
        if page.dialog.is_some() {
            return None;
        }
        let chosen = self.focus.filter(|&at| typed_into(page, at).is_some());
        chosen.or_else(|| {
            let mut blocks = page.blocks.iter();
            blocks.position(|b| matches!(b, Block::Editor { .. }))
        })
    }

    fn lay<'a>(&self, page: &'a Page<A::Msg>) -> Layout<'a, A::Msg> {
        let keyboard = self.focused(page).map_or(0, |_| rd_ui::keyboard::height());
        Layout::new(page, crate::area(), self.scroll, keyboard)
    }

    /// Starts another page at its top, with nothing chosen to type into.
    fn follow(&mut self) {
        let page = self.app.page();
        let showing = (page.title, page.tab);
        if showing != self.showing {
            (self.showing, self.scroll, self.focus) = (showing, 0, None);
        }
    }

    fn send(&mut self, message: A::Msg, device: &mut Device) {
        self.app.update(message, device);
        self.follow();
    }
}

impl<A: App> crate::App for Host<A> {
    fn draw(&self, screen: &mut Screen) {
        let page = self.app.page();
        let mut cache = self.pictures.0.borrow_mut();
        self.lay(&page)
            .draw(screen, self.focused(&page), None, &mut cache);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let page = self.app.page();
        match self.lay(&page).tapped(x, y) {
            Some(Hit::Message(message)) => self.send(message, device),
            Some(Hit::Focus(at)) => self.focus = Some(at),
            None => {}
        }
    }

    fn hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
        let page = self.app.page();
        let held = self.lay(&page).held(x, y);
        let took = held.is_some();
        if let Some(message) = held {
            self.send(message, device);
        }
        took
    }

    fn drag(&mut self, dy: i32) {
        let page = self.app.page();
        let most = self.lay(&page).most();
        let to = i64::from(self.scroll) - i64::from(dy);
        self.scroll = to.clamp(0, i64::from(most)) as u32;
    }

    fn back(&mut self) -> bool {
        let page = self.app.page();
        let back = match page.dialog {
            Some(dialog) => Some(dialog.cancel.1),
            None => page.back,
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

    fn typed(&mut self, typed: Typed, device: &mut Device) {
        let page = self.app.page();
        let make = self.focused(&page).and_then(|at| typed_into(&page, at));
        if let Some(make) = make {
            self.send(make(typed), device);
        }
    }

    fn copy(&self) -> Option<String> {
        let page = self.app.page();
        match &page.blocks[self.focused(&page)?] {
            Block::Input { value, .. } | Block::Editor { value, .. } => Some(value.clone()),
            _ => None,
        }
    }

    fn multiline(&self) -> bool {
        let page = self.app.page();
        let at = self.focused(&page);
        at.is_some_and(|at| matches!(page.blocks[at], Block::Editor { .. }))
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
        self.app.every()
    }

    fn update(&mut self, device: &mut Device) {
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
        focus: None,
        showing: Default::default(),
    })
}
