//! Writes log records to the console, and keeps them and crashes to be read later. Each record is
//! stamped with the caller the kernel reports.

#[cfg(target_os = "linux")]
mod disk;
#[cfg(target_os = "linux")]
mod store;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::log::{Crashed, NAME, Read, Write};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::sanitize;
    use std::sync::Mutex;

    let store = Mutex::new(store::Store::open(std::path::Path::new("/data/rd-logd")));

    rd_service::publish(NAME, move |peer, request| match request.method {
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

#[cfg(target_os = "linux")]
fn lock<T>(shared: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(not(target_os = "linux"))]
fn main() {}
