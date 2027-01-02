//! The `apps` service: opening applications and answering about them.
//!
//! - Here: who may ask what, and keeping up with what runs.
//! - `handover`: files and text passed between applications.
//! - `library`: what applications there are.
//! - `system`: what is asked of other services.

mod handover;
mod library;
mod system;

use crate::apps::Apps;
use handover::Waiting;
use rd_interfaces::apps::{
    CLOCK, CopyFile, Current, Erase, Forget, Home, List, NAME, OnScreen, Open, OverLock, Recent,
    Run, STATE, SaveState, Size, Stop, TakeState,
};
use rd_interfaces::{ids, init};
use rd_ipc_core::{CallError, Method, dispatch};
use rd_service::Error;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use system::{cancel_alarms, init_process, installed, open, over_lock, show, tick, work};

fn failed(error: Error) -> CallError {
    CallError::Failed(error.to_string())
}

pub fn run() -> io::Result<()> {
    let mut apps = Apps::default();
    // `--forget-soon ID SECONDS`, so that a test need not wait out the background limit.
    let args: Vec<String> = std::env::args().collect();
    if let Some([_, id, seconds]) = args.windows(3).find(|a| a[0] == "--forget-soon")
        && let Ok(seconds) = seconds.parse()
    {
        apps.forget_soon(id.clone(), Duration::from_secs(seconds));
    }
    let apps = Arc::new(Mutex::new(apps));
    let ticking = Arc::clone(&apps);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let mut apps = ticking.lock().unwrap_or_else(PoisonError::into_inner);
            // Fails while another service is restarting; the next round tries again.
            let _ = tick(&mut apps);
        }
    });

    let waiting: Mutex<Waiting> = Mutex::default();
    // Applications may make one call: the one on screen may leave it.
    rd_service::publish_to_apps(NAME, move |peer, request, files| {
        let mut apps = apps.lock().unwrap_or_else(PoisonError::into_inner);
        let front = apps.foreground_uid() == Some(peer.uid);
        let leaving = front && request.method == Home::ID;
        let handing = front && handover::handles(request.method);
        // Its own state, saved as it leaves the screen and so from the background.
        let own = [SaveState::ID, TakeState::ID, OnScreen::ID]
            .contains(&request.method)
            .then(|| apps.running_as(peer.uid))
            .flatten();
        // Clock as shipped, ringing: nothing installed later can take its ID.
        let ringing = front
            && request.method == OverLock::ID
            && apps.foreground() == Some(CLOCK)
            && installed().is_ok_and(|all| all.iter().any(|a| a.id == CLOCK && a.system));
        if !rd_service::is_system(peer.uid) && !leaving && !handing && !ringing && own.is_none() {
            return Err(CallError::PermissionDenied);
        }
        match request.method {
            CopyFile::ID => {
                let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
                let passed = handover::to_copy(&mut waiting, apps.foreground());
                drop((waiting, apps));
                handover::copy(request, passed, files)
            }
            method if handover::handles(method) => {
                let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
                handover::call(&mut apps, &mut waiting, request, files)
            }
            Open::ID => dispatch::<Open>(request, |id| {
                open(&mut apps, &id).map_err(failed)?;
                println!("[APPS] opened {id}");
                Ok(())
            }),
            Run::ID => dispatch::<Run>(request, |id| {
                if peer.uid != ids::TIME {
                    return Err(CallError::PermissionDenied);
                }
                work(&mut apps, &id).map_err(failed)?;
                println!("[APPS] started {id} in the background");
                Ok(())
            }),
            Erase::ID => dispatch::<Erase>(request, |()| {
                if peer.uid != ids::SETTINGS {
                    return Err(CallError::PermissionDenied);
                }
                println!("[APPS] erasing the device");
                init_process()
                    .and_then(|mut init| Ok(init.invoke::<init::Erase>(&())?))
                    .map_err(failed)
            }),
            OnScreen::ID => dispatch::<OnScreen>(request, |()| Ok(front)),
            OverLock::ID => dispatch::<OverLock>(request, |on| {
                over_lock(on.then_some(peer.uid)).map_err(failed)
            }),
            Home::ID => dispatch::<Home>(request, |()| {
                apps.home(Instant::now());
                show(&apps).map_err(failed)?;
                println!("[APPS] home");
                Ok(())
            }),
            Current::ID => {
                dispatch::<Current>(request, |()| Ok(apps.foreground().map(str::to_owned)))
            }
            Recent::ID => dispatch::<Recent>(request, |()| {
                let all = library::all().map_err(failed)?;
                let recent = apps.recent().into_iter();
                Ok(recent
                    .filter_map(|(id, uid)| {
                        let app = all.iter().find(|a| a.id == id)?.clone();
                        Some(rd_interfaces::apps::RecentApp { app, uid })
                    })
                    .collect())
            }),
            Forget::ID => dispatch::<Forget>(request, |id| {
                if rd_interfaces::apps::system_uid(&id).is_none() {
                    init_process()
                        .and_then(|mut i| Ok(i.invoke::<init::Stop>(&id)?))
                        .map_err(failed)?;
                }
                apps.forget(&id);
                println!("[APPS] forgot {id}");
                Ok(())
            }),
            Size::ID => dispatch::<Size>(request, |id| {
                init_process()
                    .and_then(|mut i| Ok(i.invoke::<init::Size>(&id)?))
                    .map_err(failed)
            }),
            SaveState::ID => dispatch::<SaveState>(request, |state| {
                let id = own.as_deref().ok_or(CallError::PermissionDenied)?;
                if state.len() > STATE {
                    return Err(CallError::InvalidArguments);
                }
                apps.save(id, state);
                Ok(())
            }),
            TakeState::ID => dispatch::<TakeState>(request, |()| {
                let id = own.as_deref().ok_or(CallError::PermissionDenied)?;
                Ok(apps.take(id))
            }),
            Stop::ID => dispatch::<Stop>(request, |id| {
                init_process()
                    .and_then(|mut i| Ok(i.invoke::<init::Stop>(&id)?))
                    .map_err(failed)?;
                cancel_alarms(&id);
                // Stopped by the user, it starts afresh.
                apps.save(&id, Vec::new());
                println!("[APPS] stopped {id}");
                Ok(())
            }),
            _ => dispatch::<List>(request, |()| library::all().map_err(failed)),
        }
    })
}
