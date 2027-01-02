//! Writes log records to the console, and keeps them and crashes to be read later. Each record is
//! stamped with the caller the kernel reports.

#[cfg(target_os = "linux")]
mod disk;
#[cfg(target_os = "linux")]
mod store;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::log::{Crashed, NAME, Note, Read, Write};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::sanitize;
    use std::sync::Mutex;

    let store = Mutex::new(store::Store::open(std::path::Path::new("/data/rd-logd")));

    // Applications may add to their own crash reports, and nothing else.
    rd_service::publish_to_apps(NAME, move |peer, request, _| match request.method {
        Note::ID => dispatch::<Note>(request, |trace| {
            let caught = matches!(trace, rd_interfaces::log::Trace::Caught { .. });
            let name = caught.then(|| application(peer.uid)).flatten();
            lock(&store).note((peer.uid, peer.pid.unsigned_abs()), name, trace);
            Ok(())
        }),
        _ if !rd_service::is_system(peer.uid) => Err(CallError::PermissionDenied),
        Crashed::ID => dispatch::<Crashed>(request, |exit| {
            if peer.uid != 0 {
                return Err(CallError::PermissionDenied);
            }
            lock(&store).crashed(exit);
            Ok(())
        }),
        Read::ID => dispatch::<Read>(
            request,
            |(kind, before)| Ok(lock(&store).page(kind, before)),
        ),
        _ => dispatch::<Write>(request, |(level, message)| {
            let message = sanitize(&message);
            let pid = peer.pid.unsigned_abs();
            println!("[LOG] {level:?} pid={pid} uid={}: {message}", peer.uid);
            lock(&store).write(level, (pid, peer.uid), message);
            Ok(())
        }),
    })
}

/// The application that runs as `uid`, if the package service knows it.
#[cfg(target_os = "linux")]
fn application(uid: u32) -> Option<String> {
    use rd_interfaces::packages::{List, NAME};
    let mut service = rd_service::connect(NAME).ok()?;
    let all = service.invoke::<List>(&()).ok()?;
    all.into_iter().find(|a| a.uid == uid).map(|a| a.id)
}

#[cfg(target_os = "linux")]
fn lock<T>(shared: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(not(target_os = "linux"))]
fn main() {}
