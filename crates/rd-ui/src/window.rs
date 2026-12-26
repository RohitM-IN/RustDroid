//! A window on the compositor, and the request to open one.

use crate::{Canvas, OPEN_TOPIC};
use rd_buffer::Buffer;
use rd_interfaces::events::{Publish, Since};
use rd_interfaces::window::{Commit, Create, Destroy, Event, NAME, NextEvent, Placement};
use rd_interfaces::{events, window};
use rd_service::{Error, connect};
use std::os::fd::AsFd;
use std::thread;
use std::time::Duration;

/// A surface and its buffer. Calls other than waiting for events use a new connection, because
/// the compositor closes idle ones.
pub struct Window {
    surface: u32,
    buffer: Buffer,
    events: rd_service::Client,
}

impl Window {
    pub fn open(at: Placement) -> Result<Self, Error> {
        let mut events = connect(window::NAME)?;
        let surface = events.invoke::<Create>(&at)?;
        Ok(Self {
            surface,
            buffer: Buffer::new(at.width, at.height)?,
            events,
        })
    }

    /// Shows a canvas of the window's size.
    pub fn show(&self, canvas: &Canvas) -> Result<(), Error> {
        self.buffer.write(canvas.pixels())?;
        connect(NAME)?.invoke_with_files::<Commit>(&self.surface, &[self.buffer.as_fd()])?;
        Ok(())
    }

    /// Waits up to about a second.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        Ok(self.events.invoke::<NextEvent>(&())?)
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
}

impl OpenWatch {
    /// Whether the application has been asked to open since the last call.
    pub fn requested(&mut self) -> Result<bool, Error> {
        let mut requested = false;
        let mut bus = connect(events::NAME)?;
        loop {
            let page = bus.invoke::<Since>(&(OPEN_TOPIC.into(), self.seen))?;
            let Some(last) = page.last() else {
                return Ok(requested);
            };
            self.seen = last.sequence;
            requested |= page.iter().any(|e| e.payload == self.name.as_bytes());
        }
    }
}

/// Starts watching for requests, ignoring any made before now.
pub fn watch_open(name: &str) -> OpenWatch {
    let mut watch = OpenWatch {
        name: name.into(),
        seen: 0,
    };
    while watch.requested().is_err() {
        thread::sleep(Duration::from_millis(200));
    }
    watch
}

/// Blocks until the application is asked to open.
pub fn wait_open(watch: &mut OpenWatch) {
    while !watch.requested().unwrap_or_else(|_| {
        // The event service may have restarted, and with it the numbering.
        watch.seen = 0;
        false
    }) {
        thread::sleep(Duration::from_millis(200));
    }
}
