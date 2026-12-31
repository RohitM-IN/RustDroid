//! System configuration. Values live in memory until there is persistent storage.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::config::{Get, ICONS, NAME, Set, THEME, TIME_OFFSET, Watch};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_service::is_system;
    use rd_system_services::{Config, require_system};
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    let path = "/etc/rustdroid/system.conf";
    let config = match std::fs::read_to_string(path) {
        Ok(text) => Config::parse(&text).map_err(std::io::Error::other)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e),
    };
    // Changes are stored on the data partition, when there is one, over the shipped defaults.
    let directory = std::path::Path::new("/data/rd-configd");
    let stored = directory.is_dir().then(|| directory.join("system.conf"));
    let mut config = config;
    let mut changes = Config::default();
    if let Some(path) = &stored {
        match std::fs::read_to_string(path) {
            Ok(text) => match Config::parse(&text) {
                Ok(saved) => changes = saved,
                Err(e) => println!("[CONFIG] ignoring {}: {e}", path.display()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => println!("[CONFIG] cannot read {}: {e}", path.display()),
        }
    } else {
        println!("[CONFIG] no data partition; changes will not survive a restart");
    }
    config.merge(&changes);
    let state = Mutex::new((config, changes));
    let own_uid = nix::unistd::getuid().as_raw();

    let started = SystemTime::now().duration_since(UNIX_EPOCH);
    let announced = rd_service::Changes::new(started.map_or(0, |age| age.as_nanos() as u64));
    let told = announced.clone();

    rd_service::publish_watched::<Watch, _>(NAME, announced, move |peer, request, _| {
        let mut state = state
            .lock()
            .map_err(|_| CallError::Failed("poisoned".into()))?;
        match request.method {
            Set::ID => dispatch::<Set>(request, |(key, value)| {
                require_system(peer.uid, own_uid)?;
                let (config, changes) = &mut *state;
                config.set(&key, &value)?;
                changes.set(&key, &value)?;
                if let Some(path) = &stored {
                    replace_file(path, &changes.serialize())
                        .map_err(|e| CallError::Failed(format!("not saved: {e}")))?;
                }
                told.changed();
                Ok(())
            }),
            // Says only that something changed, which tells nothing.
            Watch::ID => dispatch::<Watch>(request, |()| Ok(told.version())),
            _ => dispatch::<Get>(request, |key| {
                if !is_system(peer.uid) && ![THEME, ICONS, TIME_OFFSET].contains(&key.as_str()) {
                    return Err(CallError::PermissionDenied);
                }
                Ok(state.0.get(&key))
            }),
        }
    })
}

/// Writes through a temporary file, so that power loss leaves the old or the new contents.
#[cfg(target_os = "linux")]
fn replace_file(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    let temporary = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temporary, path)?;
    // The rename itself is durable once the directory is.
    std::fs::File::open(path.parent().unwrap_or(path))?.sync_all()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
