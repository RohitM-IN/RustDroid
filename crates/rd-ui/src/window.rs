//! A window on the compositor, and the request to open one.

use crate::{Canvas, OPEN_TOPIC, changes};
use rd_buffer::Buffer;
use rd_interfaces::events::{Publish, Since, Wait};
use rd_interfaces::window::{Commit, Create, Destroy, Event, NAME, NextEvents, Placement};
use rd_interfaces::{events, window};
use rd_ipc_core::Method;
use rd_service::{Error, connect};
use std::os::fd::AsFd;
use std::thread;
use std::time::Duration;

/// A surface and its buffer. One connection waits for events and another shows pictures, so
/// that neither is held up by the other.
pub struct Window {
    surface: u32,
    buffer: Buffer,
    size: (u32, u32),
    /// What the compositor has, to send only what differs.
    shown: Vec<u8>,
    events: rd_service::Client,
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
            commits: connect(window::NAME)?,
        })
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

    pub fn close(self) -> Result<(), Error> {
        connect(NAME)?.invoke::<Destroy>(&self.surface)?;
        Ok(())
    }
}

/// Asks the application called `name` to open. Only system services may.
pub fn request_open(name: &str) -> Result<(), Error> {
    connect(events::NAME)?.invoke::<Publish>(&(OPEN_TOPIC.into(), name.into()))?;
    Ok(())
}

/// Remembers which requests have been seen.
pub struct OpenWatch {
    name: String,
    seen: u64,
    bus: Option<rd_service::Client>,
}

impl OpenWatch {
    fn ask<M>(&mut self) -> Result<bool, Error>
    where
        M: Method<Args = (String, u64), Reply = Vec<events::Event>>,
    {
        let bus = match &mut self.bus {
            Some(bus) => bus,
            none => none.insert(connect(events::NAME)?),
        };
        let page = bus.invoke::<M>(&(OPEN_TOPIC.into(), self.seen));
        let page = page.inspect_err(|_| self.bus = None)?;
        if let Some(last) = page.last() {
            self.seen = last.sequence;
        }
        Ok(page.iter().any(|e| e.payload == self.name.as_bytes()))
    }

    /// Whether the application has been asked to open since the last call.
    pub fn requested(&mut self) -> Result<bool, Error> {
        let mut requested = false;
        loop {
            let before = self.seen;
            requested |= self.ask::<Since>()?;
            if self.seen == before {
                return Ok(requested);
            }
        }
    }
}

/// Starts watching for requests, ignoring any made before now.
pub fn watch_open(name: &str) -> OpenWatch {
    let mut watch = OpenWatch {
        name: name.into(),
        seen: 0,
        bus: None,
    };
    while watch.requested().is_err() {
        thread::sleep(Duration::from_millis(200));
    }
    watch
}

/// Blocks until the application is asked to open. Returns as soon as it is.
pub fn wait_open(watch: &mut OpenWatch) {
    loop {
        match watch.ask::<Wait>() {
            Ok(true) => return,
            Ok(false) => {}
            Err(_) => {
                // The event service may have restarted, and with it the numbering.
                watch.seen = 0;
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
}
