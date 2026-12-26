//! System configuration. Values live in memory until there is persistent storage.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::config::{Get, NAME, Set};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::{Config, require_system};
    use std::sync::Mutex;

    let path = "/etc/rustdroid/system.conf";
    let config = match std::fs::read_to_string(path) {
        Ok(text) => Config::parse(&text).map_err(std::io::Error::other)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e),
    };
    let config = Mutex::new(config);
    let own_uid = nix::unistd::getuid().as_raw();

    rd_service::publish(NAME, move |peer, request| {
        let mut config = config
            .lock()
            .map_err(|_| CallError::Failed("poisoned".into()))?;
        match request.method {
            Set::ID => dispatch::<Set>(request, |(key, value)| {
                require_system(peer.uid, own_uid)?;
                config.set(&key, &value)
            }),
            _ => dispatch::<Get>(request, |key| Ok(config.get(&key))),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
