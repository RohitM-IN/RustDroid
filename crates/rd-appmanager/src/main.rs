//! The application manager: opens applications, keeps one on screen and stops idle ones.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod apps;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::apps::Apps;
    use rd_interfaces::apps::{
        App, BROWSER, BROWSER_PROGRAM, Current, Home, List, NAME, Open, OpenFile, SETTINGS, STATE,
        SaveState, SendText, Size, Stop, THEMES, TakeFile, TakeState, TakeText, TextTargets,
        system_uid,
    };
    use rd_interfaces::window::SetForeground;
    use rd_interfaces::{init, packages, time, window};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_ipc_local::Client;
    use rd_service::{Error, connect, runtime_dir};
    use std::io;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    /// Applications of the system image listed after the others.
    const LATER: [&str; 5] = [
        "com.rustdroid.calculator",
        "com.rustdroid.clock",
        "com.rustdroid.files",
        "com.rustdroid.notes",
        "com.rustdroid.music",
    ];

    /// The one application that may hand a file to another, and those that can take one.
    const FILES: &str = "com.rustdroid.files";
    const TAKES_FILES: [&str; 1] = ["com.rustdroid.notes"];

    /// A file in a place that applications share, named without any way out of it.
    fn shared_path(path: &str) -> bool {
        (path.starts_with("/shared/") || path.starts_with("/sdcard/"))
            && !path.split('/').any(|part| part == "..")
    }

    fn init_process() -> Result<Client, Error> {
        let socket = runtime_dir().join(init::SOCKET);
        Ok(Client::connect(socket, Duration::from_secs(5))?)
    }

    fn installed() -> Result<Vec<packages::Installed>, Error> {
        Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
    }

    /// The installed applications that take text, leaving out the one that has it.
    fn text_targets(from: Option<&str>) -> Result<Vec<App>, Error> {
        let takers = installed()?.into_iter();
        Ok(takers
            .filter(|a| a.takes_text && from != Some(a.id.as_str()))
            .map(|a| App {
                id: a.id,
                name: a.name,
                icon: a.icon,
                removable: !a.system,
            })
            .collect())
    }

    fn show(apps: &Apps) -> Result<(), Error> {
        connect(window::NAME)?.invoke::<SetForeground>(&apps.foreground_uid())?;
        Ok(())
    }

    /// So that a force stopped application is not opened again by itself.
    fn cancel_alarms(id: &str) {
        let cancelled =
            connect(time::NAME).and_then(|mut t| Ok(t.invoke::<time::CancelAll>(&id.to_owned())?));
        if let Err(error) = cancelled {
            println!("[APPS] cannot cancel the alarms of {id}: {error}");
        }
    }

    fn open(apps: &mut Apps, id: &str) -> Result<(), Error> {
        let uid = if let Some(uid) = system_uid(id) {
            uid
        } else {
            // Starts it, or finds it running. Init refuses what is not installed.
            init_process()?.invoke::<init::Start>(&id.to_owned())?
        };
        apps.open(id, uid, Instant::now());
        show(apps)
    }

    /// Catches up with applications that exited or were removed, and with a new compositor.
    fn tick(apps: &mut Apps) -> Result<(), Error> {
        let running = init_process()?.invoke::<init::Running>(&())?;
        let installed: Vec<_> = installed()?.into_iter().map(|a| a.id).collect();
        for id in apps.reconcile(&running, &installed, Instant::now()) {
            init_process()?.invoke::<init::Stop>(&id)?;
        }
        show(apps)
    }

    pub fn run() -> io::Result<()> {
        let apps = Arc::new(Mutex::new(Apps::default()));

        let ticking = Arc::clone(&apps);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let mut apps = ticking.lock().unwrap_or_else(PoisonError::into_inner);
                // Fails while another service is restarting; the next round tries again.
                let _ = tick(&mut apps);
            }
        });

        // The file waiting for an application to ask for it.
        let waiting: Mutex<Option<(String, String)>> = Mutex::default();
        // The text waiting likewise.
        let text_waiting: Mutex<Option<(String, String)>> = Mutex::default();
        let failed = |e: Error| CallError::Failed(e.to_string());
        // Applications may make one call: the one on screen may leave it.
        rd_service::publish_to_apps(NAME, move |peer, request, _| {
            let mut apps = apps.lock().unwrap_or_else(PoisonError::into_inner);
            let leaving = request.method == Home::ID && apps.foreground_uid() == Some(peer.uid);
            let front = apps.foreground_uid() == Some(peer.uid);
            let handing = front
                && ((request.method == OpenFile::ID && apps.foreground() == Some(FILES))
                    || [TakeFile::ID, TextTargets::ID, SendText::ID, TakeText::ID]
                        .contains(&request.method));
            // Its own state, saved as it leaves the screen and so from the background.
            let own = [SaveState::ID, TakeState::ID]
                .contains(&request.method)
                .then(|| apps.running_as(peer.uid))
                .flatten();
            if !rd_service::is_system(peer.uid) && !leaving && !handing && own.is_none() {
                return Err(CallError::PermissionDenied);
            }
            match request.method {
                Open::ID => dispatch::<Open>(request, |id| {
                    open(&mut apps, &id).map_err(failed)?;
                    println!("[APPS] opened {id}");
                    Ok(())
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
                Size::ID => dispatch::<Size>(request, |id| {
                    init_process()
                        .and_then(|mut i| Ok(i.invoke::<init::Size>(&id)?))
                        .map_err(failed)
                }),
                OpenFile::ID => dispatch::<OpenFile>(request, |(id, path)| {
                    if !TAKES_FILES.contains(&id.as_str()) || !shared_path(&path) {
                        return Err(CallError::PermissionDenied);
                    }
                    open(&mut apps, &id).map_err(failed)?;
                    println!("[APPS] opened {id}");
                    *waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some((id, path));
                    Ok(())
                }),
                TakeFile::ID => dispatch::<TakeFile>(request, |()| {
                    let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
                    let mine = waiting
                        .as_ref()
                        .is_some_and(|(id, _)| apps.foreground() == Some(id.as_str()));
                    Ok(if mine {
                        waiting.take().map(|(_, path)| path)
                    } else {
                        None
                    })
                }),
                TextTargets::ID => dispatch::<TextTargets>(request, |()| {
                    text_targets(apps.foreground()).map_err(failed)
                }),
                SendText::ID => dispatch::<SendText>(request, |(id, text)| {
                    let takers = text_targets(apps.foreground()).map_err(failed)?;
                    if text.len() > STATE || !takers.iter().any(|a| a.id == id) {
                        return Err(CallError::PermissionDenied);
                    }
                    open(&mut apps, &id).map_err(failed)?;
                    println!("[APPS] opened {id}");
                    let mut waiting = text_waiting.lock().unwrap_or_else(PoisonError::into_inner);
                    *waiting = Some((id, text));
                    Ok(())
                }),
                TakeText::ID => dispatch::<TakeText>(request, |()| {
                    let mut waiting = text_waiting.lock().unwrap_or_else(PoisonError::into_inner);
                    let mine = waiting
                        .as_ref()
                        .is_some_and(|(id, _)| apps.foreground() == Some(id.as_str()));
                    Ok(if mine {
                        waiting.take().map(|(_, text)| text)
                    } else {
                        None
                    })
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
                _ => dispatch::<List>(request, |()| {
                    let settings = App {
                        id: SETTINGS.into(),
                        name: "Settings".into(),
                        icon: "settings".into(),
                        removable: false,
                    };
                    let themes = App {
                        id: THEMES.into(),
                        name: "Themes".into(),
                        icon: "themes".into(),
                        removable: false,
                    };
                    let (mut later, others): (Vec<_>, Vec<_>) = installed()
                        .map_err(failed)?
                        .into_iter()
                        .map(|a| App {
                            id: a.id,
                            name: a.name,
                            icon: a.icon,
                            removable: !a.system,
                        })
                        .partition(|a| LATER.contains(&a.id.as_str()));
                    // In the order of `LATER`, so that one added does not move the others.
                    later.sort_by_key(|a| LATER.iter().position(|&id| id == a.id));
                    // The dock takes the first few. Those in `LATER` stay out of it.
                    let all = std::iter::once(settings).chain(others);
                    let browser = std::path::Path::new(BROWSER_PROGRAM).exists().then(|| App {
                        id: BROWSER.into(),
                        name: "Browser".into(),
                        icon: "browser".into(),
                        removable: false,
                    });
                    Ok(all.chain([themes]).chain(later).chain(browser).collect())
                }),
            }
        })
    }
}
