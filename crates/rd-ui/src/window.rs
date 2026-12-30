//! A window on the compositor.

use crate::{Canvas, changes};
use rd_buffer::Buffer;
use rd_interfaces::window;
use rd_interfaces::window::{
    Commit, Copy, Create, Destroy, Event, Keys, NAME, NextEvents, Paste, Placement, Poll, Shift,
    Type, Typed, Typing,
};
use rd_service::{Error, connect};
use std::os::fd::AsFd;

/// A surface and its buffer. One connection waits for events and another shows pictures, so
/// that neither is held up by the other.
pub struct Window {
    surface: u32,
    buffer: Buffer,
    size: (u32, u32),
    /// What the compositor has, to send only what differs.
    shown: Vec<u8>,
    events: rd_service::Client,
    /// Whether the keyboard has been asked for.
    typing: Option<Keys>,
    commits: rd_service::Client,
}

impl Window {
    pub fn open(at: Placement) -> Result<Self, Error> {
        let mut events = connect(window::NAME)?;
        let surface = events.invoke::<Create>(&at)?;
        Ok(Self {
            surface,
            buffer: Buffer::new(at.width, at.height)?,
            size: (at.width, at.height),
            shown: Vec::new(),
            events,
            typing: None,
            commits: connect(window::NAME)?,
        })
    }

    /// The surface that events name.
    pub fn id(&self) -> u32 {
        self.surface
    }

    /// Draws it this far below its place, or above if negative. For the system's windows.
    pub fn shift(&mut self, down: i32) -> Result<(), Error> {
        Ok(self.commits.invoke::<Shift>(&(self.surface, down))?)
    }

    /// Asks for the keyboard, or lets it go. Its keys arrive as [`Event::Typed`]. Cheap to
    /// call again with what is already so.
    pub fn typing(&mut self, on: bool) -> Result<(), Error> {
        self.typing_with(on.then_some(Keys::Text))
    }

    /// As [`Window::typing`], saying which keys to show.
    pub fn typing_with(&mut self, keys: Option<Keys>) -> Result<(), Error> {
        if keys != self.typing {
            self.commits = connect(NAME)?;
            self.commits.invoke::<Typing>(&(self.surface, keys))?;
            self.typing = keys;
        }
        Ok(())
    }

    /// Types into whatever asked for the keyboard. For the keyboard itself.
    pub fn type_key(&mut self, typed: Typed) -> Result<(), Error> {
        // The compositor closes idle connections.
        if self.commits.invoke::<Type>(&typed).is_err() {
            self.commits = connect(NAME)?;
            self.commits.invoke::<Type>(&typed)?;
        }
        Ok(())
    }

    /// Puts text on the clipboard. `false` if the system refused.
    pub fn copy(&mut self, text: &str) -> bool {
        let fresh = connect(NAME).map(|commits| self.commits = commits);
        fresh.is_ok() && self.commits.invoke::<Copy>(&text.to_owned()).is_ok()
    }

    /// What is on the clipboard, if anything and if this window is the one in use.
    pub fn paste(&mut self) -> Option<String> {
        self.commits = connect(NAME).ok()?;
        self.commits.invoke::<Paste>(&()).ok()?
    }

    /// Shows a canvas of the window's size. Only the areas that changed are copied.
    pub fn show(&mut self, canvas: &Canvas) -> Result<(), Error> {
        let pixels = canvas.pixels();
        let areas = changes(&self.shown, pixels, self.size);
        for &area in &areas {
            self.buffer
                .write_area(pixels, area.x, area.y, area.width, area.height)?;
            let placed = Placement {
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height,
            };
            self.commit(placed)?;
        }
        if self.shown.len() != pixels.len() {
            self.shown = pixels.to_vec();
            return Ok(());
        }
        let stride = self.size.0 as usize * 4;
        for area in areas {
            let width = area.width as usize * 4;
            for y in area.y..area.y + area.height {
                let at = y as usize * stride + area.x as usize * 4;
                self.shown[at..at + width].copy_from_slice(&pixels[at..at + width]);
            }
        }
        Ok(())
    }

    fn commit(&mut self, area: Placement) -> Result<(), Error> {
        let args = (self.surface, area);
        let files = [self.buffer.as_fd()];
        if self
            .commits
            .invoke_with_files::<Commit>(&args, &files)
            .is_err()
        {
            // The compositor closes idle connections.
            self.commits = connect(NAME)?;
            self.commits.invoke_with_files::<Commit>(&args, &files)?;
        }
        Ok(())
    }

    /// Everything that happened since the last call. Waits up to about a second for something.
    pub fn next_events(&mut self) -> Result<Vec<Event>, Error> {
        Ok(self.events.invoke::<NextEvents>(&())?)
    }

    /// What happened since the last call, without waiting.
    pub fn poll_events(&mut self) -> Result<Vec<Event>, Error> {
        Ok(self.events.invoke::<Poll>(&())?)
    }

    pub fn close(self) -> Result<(), Error> {
        connect(NAME)?.invoke::<Destroy>(&self.surface)?;
        Ok(())
    }
}
