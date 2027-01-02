//! The package service: installs, updates, removes and lists applications.

#[cfg(target_os = "linux")]
mod store;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::store::Store;
    use rd_interfaces::ids;
    use rd_interfaces::packages::{Install, Installed, List, NAME, Remove};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_package::MAX_PACKAGE;
    use std::fs::File;
    use std::io::{self, Read, Seek};
    use std::os::fd::OwnedFd;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};

    /// Init makes it, on the data partition.
    const APPS: &str = "/data/apps";

    /// Applications shipped in the system image.
    const BUNDLED: &str = "/usr/share/rustdroid/apps";

    /// Where `scripts/app.sh` adds a developer's package to the boot image.
    const SIDELOAD: &str = "/usr/share/rustdroid/sideload";

    type InstallFn = fn(&mut Store, &[u8]) -> Result<Option<Installed>, String>;

    fn install_from(store: &mut Store, directory: &str, install: InstallFn) {
        let Ok(found) = std::fs::read_dir(directory) else {
            return;
        };
        // In a fixed order, so that each image gives them the same user IDs.
        let mut paths: Vec<_> = found.filter_map(|entry| Some(entry.ok()?.path())).collect();
        paths.sort();
        for path in paths {
            let installed = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|package| install(store, &package));
            match installed {
                Ok(Some(app)) => println!("[PACKAGES] installed {} {}", app.id, app.version),
                Ok(None) => {}
                Err(e) => println!("[PACKAGES] cannot install {}: {e}", path.display()),
            }
        }
    }

    /// Reads a package from a file the caller opened.
    fn read(file: OwnedFd) -> Result<Vec<u8>, CallError> {
        let failed = |e: io::Error| CallError::Failed(format!("cannot read the package: {e}"));
        let mut file = File::from(file);
        // Reading anything but a file could block forever.
        if !file.metadata().map_err(failed)?.is_file() {
            return Err(CallError::InvalidArguments);
        }
        file.rewind().map_err(failed)?;
        let mut package = Vec::new();
        // One byte over the limit, so that `verify` sees it was too large.
        file.take(MAX_PACKAGE as u64 + 1)
            .read_to_end(&mut package)
            .map_err(failed)?;
        Ok(package)
    }

    fn is_looks(package: &[u8]) -> bool {
        rd_package::verify(package).is_ok_and(|p| p.manifest.looks_only())
    }

    pub fn run() -> io::Result<()> {
        // Without a data partition there is nowhere to install to; say so to callers.
        let store = if Path::new(APPS).is_dir() {
            let mut store = Store::open(APPS)?;
            install_from(&mut store, BUNDLED, Store::install_bundled);
            install_from(&mut store, SIDELOAD, Store::sideload);
            Some(store)
        } else {
            println!("[PACKAGES] no data partition; nothing can be installed");
            None
        };
        let store = store.map(Mutex::new);
        let own_uid = std::fs::metadata("/proc/self")?.uid();

        // Applications are refused. Of the system, only settings and the debugging service may
        // change what is installed.
        rd_service::publish_to_apps(NAME, move |peer, request, mut files| {
            if !rd_service::is_system(peer.uid) {
                return Err(CallError::PermissionDenied);
            }
            let mut store = store
                .as_ref()
                .ok_or_else(|| CallError::Failed("no data partition".into()))?
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let may_change = || {
                if [0, ids::SETTINGS, ids::DEBUG, own_uid].contains(&peer.uid) {
                    Ok(())
                } else {
                    Err(CallError::PermissionDenied)
                }
            };
            match request.method {
                Install::ID => dispatch::<Install>(request, |()| {
                    if peer.uid != ids::THEMES {
                        may_change()?;
                    }
                    let package = read(files.pop().ok_or(CallError::InvalidArguments)?)?;
                    // The theme store may add looks, and nothing that runs.
                    if peer.uid == ids::THEMES && !is_looks(&package) {
                        return Err(CallError::PermissionDenied);
                    }
                    let installed = store.install(&package).map_err(CallError::Failed)?;
                    println!(
                        "[PACKAGES] installed {} {}",
                        installed.id, installed.version
                    );
                    Ok(installed)
                }),
                Remove::ID => dispatch::<Remove>(request, |id| {
                    let looks = store.list().iter().any(|a| a.id == id && a.looks_only);
                    if !(peer.uid == ids::THEMES && looks) {
                        may_change()?;
                    }
                    store.remove(&id).map_err(CallError::Failed)?;
                    println!("[PACKAGES] removed {id}");
                    Ok(())
                }),
                _ => dispatch::<List>(request, |()| Ok(store.list())),
            }
        })
    }
}
