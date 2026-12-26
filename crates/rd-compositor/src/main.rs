//! The compositor: owns the screen and the input devices, and serves `rustdroid.window`.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_buffer::Buffer;
    use rd_compositor::{Manager, Owner};
    use rd_hal::{DisplayHal, InputHal, InputSource};
    use rd_hal_linux::{Evdev, Kms};
    use rd_interfaces::ids;
    use rd_interfaces::window::{
        Commit, Create, Destroy, Event, Info, NAME, NextEvents, Placement, Poll, SetForeground,
    };
    use rd_ipc_core::{CallError, Method, dispatch};
    use std::io;
    use std::os::fd::OwnedFd;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    const BACKGROUND: u32 = 0x0B_0B_12;

    struct State {
        manager: Manager,
        /// The screen is out of date.
        dirty: bool,
    }

    struct Shared {
        state: Mutex<State>,
        /// Signalled when there is something to draw or an event to collect.
        changed: Condvar,
    }

    impl Shared {
        fn lock(&self) -> MutexGuard<'_, State> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    /// Passes what a device reports to the window manager, until the device goes.
    fn read_input(shared: &Shared, mut source: Box<dyn InputSource>) {
        loop {
            let events = match source.next_events() {
                Ok(events) => events,
                Err(e) => {
                    println!("[COMPOSITOR] Lost {}: {e}", source.name());
                    return;
                }
            };
            let mut state = shared.lock();
            for event in events {
                state.dirty |= state.manager.input(event);
            }
            shared.changed.notify_all();
        }
    }

    /// Draws a frame whenever the screen is out of date. It has a thread of its own, so that
    /// changes made while one frame is drawn are combined into the next.
    fn draw(shared: &Shared, screen: &impl DisplayHal) {
        loop {
            let mut state = shared.lock();
            while !state.dirty {
                state = shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            state.dirty = false;
            let frame = state.manager.frame();
            // Not held while drawing, which takes a while.
            drop(state);
            if let Err(e) = screen.present(&frame) {
                println!("[COMPOSITOR] cannot draw: {e}");
            }
        }
    }

    /// Takes away the windows of programs that have exited.
    fn forget_the_dead(shared: &Shared) {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let mut state = shared.lock();
            let alive =
                |owner: Owner| std::path::Path::new(&format!("/proc/{}", owner.pid)).exists();
            if state.manager.retain_clients(alive) {
                state.dirty = true;
                shared.changed.notify_all();
            }
        }
    }

    /// Copies a changed area of a window from the buffer its owner sent.
    fn commit(
        shared: &Shared,
        owner: Owner,
        id: u32,
        area: Placement,
        file: OwnedFd,
    ) -> Result<(), CallError> {
        let (width, height) = shared.lock().manager.size(owner, id)?;
        // Read without holding the lock, so that a large buffer stalls nobody.
        let pixels = Buffer::from_fd(file, width, height)
            .and_then(|buffer| buffer.read_area(area.x, area.y, area.width, area.height))
            .map_err(|_| CallError::InvalidArguments)?;
        let mut state = shared.lock();
        state.manager.commit(owner, id, area, pixels)?;
        state.dirty = true;
        shared.changed.notify_all();
        Ok(())
    }

    /// A client's waiting events. Waits a while if there are none.
    fn next_events(shared: &Shared, owner: Owner) -> Vec<Event> {
        // Shorter than the client's timeout.
        let (mut state, _) = shared
            .changed
            .wait_timeout_while(shared.lock(), Duration::from_secs(1), |s| {
                !s.manager.has_event(owner)
            })
            .unwrap_or_else(PoisonError::into_inner);
        state.manager.take_events(owner)
    }

    pub fn run() -> io::Result<()> {
        // Failing exits, and init grants the devices again before the next attempt.
        let screen = Kms::open(Kms::DEVICE)?;
        let sources = Evdev::default().open_all()?;
        if sources.is_empty() {
            return Err(io::Error::other("no readable input device"));
        }
        let info = screen.info()?;
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                manager: Manager::new(info.width, info.height, BACKGROUND)
                    .with_home(ids::LAUNCHER)
                    .with_bar(ids::BAR)
                    .with_dialog(ids::DIALOG)
                    .with_apps(),
                dirty: true,
            }),
            changed: Condvar::new(),
        });

        for source in sources {
            println!("[COMPOSITOR] Reading {}", source.name());
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || read_input(&shared, source));
        }
        let drawing = Arc::clone(&shared);
        std::thread::spawn(move || draw(&drawing, &screen));
        let cleaning = Arc::clone(&shared);
        std::thread::spawn(move || forget_the_dead(&cleaning));

        // The calls of `rustdroid.window`, answered on this thread.
        rd_service::publish_to_apps(NAME, move |peer, request, mut files| {
            let owner = Owner {
                pid: peer.pid,
                uid: peer.uid,
            };
            match request.method {
                Create::ID => {
                    dispatch::<Create>(request, |at| shared.lock().manager.create(owner, at))
                }
                Commit::ID => dispatch::<Commit>(request, |(id, area)| {
                    let file = files.pop().ok_or(CallError::InvalidArguments)?;
                    commit(&shared, owner, id, area, file)
                }),
                Destroy::ID => dispatch::<Destroy>(request, |id| {
                    let mut state = shared.lock();
                    state.manager.destroy(owner, id)?;
                    state.dirty = true;
                    shared.changed.notify_all();
                    Ok(())
                }),
                NextEvents::ID => {
                    dispatch::<NextEvents>(request, |()| Ok(next_events(&shared, owner)))
                }
                Poll::ID => {
                    dispatch::<Poll>(request, |()| Ok(shared.lock().manager.take_events(owner)))
                }
                SetForeground::ID => dispatch::<SetForeground>(request, |uid| {
                    if ![0, ids::APPS].contains(&owner.uid) {
                        return Err(CallError::PermissionDenied);
                    }
                    let mut state = shared.lock();
                    if state.manager.set_foreground(uid) {
                        state.dirty = true;
                        shared.changed.notify_all();
                    }
                    Ok(())
                }),
                _ => dispatch::<Info>(request, |()| Ok(shared.lock().manager.screen())),
            }
        })
    }
}
