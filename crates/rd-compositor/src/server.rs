//! The window service: taking calls, routing input and putting frames on screen.

use crate::splash::{self, Splash};
use rd_buffer::Buffer;
use rd_compositor::{Manager, Owner};
use rd_hal::{DisplayHal, InputHal, InputSource};
use rd_hal_linux::{Evdev, Kms};
use rd_interfaces::manager::Lookup;
use rd_interfaces::window::{
    Capture, Commit, Copy, Create, Destroy, Event, Info, Lift, NAME, NextEvents, Paste, Placement,
    Poll, Ready, Restyle, SetBrightness, SetForeground, SetOverLock, Shift, Snapshot, Type, Typing,
};
use rd_interfaces::{apps, config, ids, log, network, packages, permissions, storage};
use rd_ipc_core::{CallError, Method, dispatch};
use std::io;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The screen's refresh. Not every display holds a page flip back until then.
const REFRESH: Duration = Duration::from_millis(16);

const BACKGROUND: u32 = 0x0B_0B_12;

struct State {
    manager: Manager,
    /// The screen is out of date.
    dirty: bool,
    /// The boot logo hides the windows, so what is typed or tapped goes nowhere.
    covered: bool,
    /// Which of `SERVICES` have registered.
    registered: [bool; SERVICES.len()],
}

/// What has to be running before the home screen is opened, and what to call it.
const SERVICES: [(&str, &str); 7] = [
    (log::NAME, "Starting logging"),
    (config::NAME, "Reading settings"),
    (permissions::NAME, "Starting permissions"),
    (network::NAME, "Starting network"),
    (storage::NAME, "Mounting storage"),
    (packages::NAME, "Loading packages"),
    (apps::NAME, "Loading applications"),
];

/// Notes which services have registered, until all have.
fn watch_services(shared: &Shared) {
    loop {
        let found = SERVICES.map(|(name, _)| {
            rd_service::manager()
                .and_then(|mut m| Ok(m.invoke::<Lookup>(&name.to_owned())?))
                .is_ok_and(|socket| socket.is_some())
        });
        shared.lock().registered = found;
        if found.iter().all(|&there| there) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Everything the boot logo waits for, in the order it comes up.
fn steps(state: &State) -> Vec<(&'static str, bool)> {
    let (home, bar, lock) = state.manager.drawn();
    SERVICES
        .iter()
        .zip(state.registered)
        .map(|(&(_, label), there)| (label, there))
        .chain([
            ("Drawing the home bar", bar),
            ("Locking the screen", lock),
            ("Preparing home screen", home),
        ])
        .collect()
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
        if state.covered {
            continue;
        }
        for event in events {
            state.dirty |= state.manager.input(event);
        }
        shared.changed.notify_all();
    }
}

/// Draws a frame whenever the screen is out of date. It has a thread of its own, so that
/// changes made while one frame is drawn are combined into the next.
/// Until the home screen is up it draws the boot logo over, or instead of, the windows.
fn draw(shared: &Shared, screen: &impl DisplayHal, mut splash: Option<Splash>) {
    // When the last moving frame was made.
    let mut moved: Option<Instant> = None;
    // Frames of the movement under way, and when it began, to report how smooth it was.
    let mut run: Option<(Instant, u32)> = None;
    loop {
        // The next picture of the logo is due. Opening, they come as fast as the screen
        // takes them.
        if splash.as_ref().is_some_and(Splash::waiting) {
            std::thread::sleep(splash::FRAME);
        }
        if let Some(last) = moved {
            std::thread::sleep(REFRESH.saturating_sub(last.elapsed()));
        }
        let mut state = shared.lock();
        while splash.is_none() && !state.dirty {
            state = shared
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        state.dirty = false;
        // Frames follow as fast as the screen takes them while anything moves.
        let now = Instant::now();
        let passed = moved.map_or(0.0, |then| now.duration_since(then).as_secs_f32());
        state.manager.step(passed);
        moved = state.manager.animating().then_some(now);
        state.dirty |= moved.is_some();
        if moved.is_some() {
            run.get_or_insert((now, 0)).1 += 1;
        } else if let Some((began, frames)) = run.take() {
            let ms = now.duration_since(began).as_millis();
            println!("[COMPOSITOR] moved: {frames} frames in {ms} ms");
        }
        let mut frame = state.manager.frame();
        let loading = splash.as_ref().map(|_| steps(&state));
        // Not held while drawing, which takes a while.
        drop(state);
        if let (Some(logo), Some(loading)) = (&mut splash, &loading)
            && !logo.dress(&mut frame, loading)
        {
            splash = None;
        }
        if !splash.as_ref().is_some_and(Splash::waiting) {
            shared.lock().covered = false;
        }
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
        let alive = |owner: Owner| std::path::Path::new(&format!("/proc/{}", owner.pid)).exists();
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

/// A picture at another size, each pixel the mean of four from where it came.
fn shrunk(pixels: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let places = |at: u32, size: u32, full: u32| {
        [1, 3].map(|quarter| ((at * 4 + quarter) * full / (size * 4)) as usize)
    };
    let mut small = vec![0; to.0 as usize * to.1 as usize * 4];
    for (at, target) in small.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at as u32 % to.0, at as u32 / to.0);
        let rows = places(y, to.1, from.1);
        let columns = places(x, to.0, from.0);
        for (channel, target) in target.iter_mut().enumerate() {
            let sum: u32 = rows
                .iter()
                .flat_map(|row| columns.map(|column| row * from.0 as usize + column))
                .map(|pixel| u32::from(pixels[pixel * 4 + channel]))
                .sum();
            *target = (sum / 4) as u8;
        }
    }
    small
}

/// Draws the picture of an application into a buffer the caller sent.
fn snapshot(shared: &Shared, uid: u32, size: (u32, u32), file: OwnedFd) -> Result<bool, CallError> {
    let (found, screen) = {
        let state = shared.lock();
        (state.manager.picture(uid), state.manager.screen())
    };
    if size.0 == 0 || size.1 == 0 || size.0 > screen.0 || size.1 > screen.1 {
        return Err(CallError::InvalidArguments);
    }
    let Some((pixels, from)) = found else {
        return Ok(false);
    };
    // Scaled without holding the lock, which takes a while.
    Buffer::from_fd(file, size.0, size.1)
        .and_then(|buffer| buffer.write(&shrunk(&pixels, from, size)))
        .map_err(|_| CallError::InvalidArguments)?;
    Ok(true)
}

/// Draws everything on screen into a buffer the caller sent.
fn capture(shared: &Shared, file: OwnedFd) -> Result<(), CallError> {
    let (frame, (width, height)) = {
        let state = shared.lock();
        (state.manager.all(), state.manager.screen())
    };
    // Drawn without holding the lock, which takes a while.
    Buffer::from_fd(file, width, height)
        .and_then(|buffer| buffer.write(&rd_hal_linux::compose(&frame, width, height)))
        .map_err(|_| CallError::InvalidArguments)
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
    let model = rd_interfaces::device::profile();
    if (info.width, info.height) != (model.width, model.height) {
        eprintln!(
            "[COMPOSITOR] the screen is {}x{}, but the device profile says {}x{}",
            info.width, info.height, model.width, model.height
        );
    }
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            manager: Manager::new(info.width, info.height, BACKGROUND)
                .with_home(ids::LAUNCHER)
                .with_bar(ids::BAR)
                .with_lock(ids::LOCK)
                .with_keyboard(ids::KEYBOARD)
                .with_dialog(ids::DIALOG)
                .with_picker(ids::PICKER)
                .with_back_gesture()
                .with_apps()
                .with_transitions(),
            dirty: true,
            covered: true,
            registered: [false; SERVICES.len()],
        }),
        changed: Condvar::new(),
    });

    for source in sources {
        println!("[COMPOSITOR] Reading {}", source.name());
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || read_input(&shared, source));
    }
    let watching = Arc::clone(&shared);
    std::thread::spawn(move || watch_services(&watching));
    let drawing = Arc::clone(&shared);
    let logo = Splash::new((info.width, info.height));
    std::thread::spawn(move || draw(&drawing, &screen, Some(logo)));
    let cleaning = Arc::clone(&shared);
    std::thread::spawn(move || forget_the_dead(&cleaning));

    // The calls of `rustdroid.window`, answered on this thread.
    rd_service::publish_to_apps(NAME, move |peer, request, mut files| {
        let owner = Owner {
            pid: peer.pid,
            uid: peer.uid,
        };
        match request.method {
            Create::ID => dispatch::<Create>(request, |at| shared.lock().manager.create(owner, at)),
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
            NextEvents::ID => dispatch::<NextEvents>(request, |()| Ok(next_events(&shared, owner))),
            Poll::ID => {
                dispatch::<Poll>(request, |()| Ok(shared.lock().manager.take_events(owner)))
            }
            SetBrightness::ID => dispatch::<SetBrightness>(request, |percent| {
                if owner.uid != ids::BAR {
                    return Err(CallError::PermissionDenied);
                }
                let mut state = shared.lock();
                if state.manager.set_brightness(percent) {
                    state.dirty = true;
                    shared.changed.notify_all();
                }
                Ok(())
            }),
            Lift::ID => dispatch::<Lift>(request, |by| {
                if owner.uid != ids::BAR {
                    return Err(CallError::PermissionDenied);
                }
                let mut state = shared.lock();
                if state.manager.lift(by) {
                    state.dirty = true;
                    shared.changed.notify_all();
                }
                Ok(())
            }),
            Restyle::ID => dispatch::<Restyle>(request, |()| {
                if !ids::is_system(owner.uid) {
                    return Err(CallError::PermissionDenied);
                }
                shared.lock().manager.restyle();
                shared.changed.notify_all();
                Ok(())
            }),
            Ready::ID => dispatch::<Ready>(request, |()| {
                if !ids::is_system(owner.uid) {
                    return Err(CallError::PermissionDenied);
                }
                Ok(steps(&shared.lock()).iter().all(|step| step.1))
            }),
            SetOverLock::ID => dispatch::<SetOverLock>(request, |uid| {
                if ![0, ids::APPS].contains(&owner.uid) {
                    return Err(CallError::PermissionDenied);
                }
                let mut state = shared.lock();
                if state.manager.set_over_lock(uid) {
                    state.dirty = true;
                    shared.changed.notify_all();
                }
                Ok(())
            }),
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
            // The whole screen, so to the system bar alone.
            Capture::ID => dispatch::<Capture>(request, |()| {
                if owner.uid != ids::BAR {
                    return Err(CallError::PermissionDenied);
                }
                let file = files.pop().ok_or(CallError::InvalidArguments)?;
                capture(&shared, file)
            }),
            // Shows what is in another's window, so to the system bar alone.
            Snapshot::ID => dispatch::<Snapshot>(request, |(uid, width, height)| {
                if owner.uid != ids::BAR {
                    return Err(CallError::PermissionDenied);
                }
                let file = files.pop().ok_or(CallError::InvalidArguments)?;
                snapshot(&shared, uid, (width, height), file)
            }),
            Shift::ID => dispatch::<Shift>(request, |(id, down)| {
                if !ids::is_system(owner.uid) {
                    return Err(CallError::PermissionDenied);
                }
                let mut state = shared.lock();
                state.manager.shift(owner, id, down)?;
                state.dirty = true;
                shared.changed.notify_all();
                Ok(())
            }),
            Typing::ID => dispatch::<Typing>(request, |(id, keys)| {
                let mut state = shared.lock();
                state.manager.typing(owner, id, keys)?;
                state.dirty = true;
                shared.changed.notify_all();
                Ok(())
            }),
            Type::ID => dispatch::<Type>(request, |typed| {
                shared.lock().manager.type_key(owner, typed)?;
                shared.changed.notify_all();
                Ok(())
            }),
            Copy::ID => dispatch::<Copy>(request, |text| shared.lock().manager.copy(owner, &text)),
            Paste::ID => dispatch::<Paste>(request, |()| shared.lock().manager.paste(owner)),
            _ => dispatch::<Info>(request, |()| Ok(shared.lock().manager.screen())),
        }
    })
}
