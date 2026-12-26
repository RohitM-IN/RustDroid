//! The permission service: what each application may see, as the user decided.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod grants;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::grants::Grants;
    use rd_interfaces::permissions::{
        AppPermissions, Ask, Check, Decide, List, NAME, Request, State, Wait,
    };
    use rd_interfaces::{apps, ids, packages};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_service::{Error, connect, is_system};
    use std::io::{self, Write};
    use std::path::Path;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    const FILE: &str = "/data/rd-permissiond/grants";

    #[derive(Default)]
    struct Shared {
        grants: Mutex<Grants>,
        /// Signalled when the open question changes.
        changed: Condvar,
    }

    impl Shared {
        fn lock(&self) -> MutexGuard<'_, Grants> {
            self.grants.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    fn installed() -> Result<Vec<packages::Installed>, Error> {
        Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
    }

    fn foreground() -> Result<Option<String>, Error> {
        Ok(connect(apps::NAME)?.invoke::<apps::Current>(&())?)
    }

    /// Written through a temporary file, so that power loss leaves the old or the new.
    fn save(grants: &Grants) -> io::Result<()> {
        let path = Path::new(FILE);
        let temporary = path.with_extension("tmp");
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(grants.serialize().as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)?;
        std::fs::File::open(path.parent().unwrap_or(path))?.sync_all()
    }

    /// The installed application running as `uid`, if it says it wants this permission.
    fn declared(uid: u32, permission: &str) -> Result<packages::Installed, CallError> {
        installed()
            .map_err(|e| CallError::Failed(e.to_string()))?
            .into_iter()
            .find(|a| a.uid == uid && a.permissions.iter().any(|p| p == permission))
            .ok_or(CallError::PermissionDenied)
    }

    fn only(uid: u32, allowed: &[u32]) -> Result<(), CallError> {
        // In tests the daemon's own user stands in for the system.
        let test = !ids::is_system(uid) && is_system(uid);
        if uid == 0 || allowed.contains(&uid) || test {
            Ok(())
        } else {
            Err(CallError::PermissionDenied)
        }
    }

    pub fn run() -> io::Result<()> {
        let shared = Arc::new(Shared::default());
        match std::fs::read_to_string(FILE) {
            Ok(text) => *shared.lock() = Grants::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => println!("[PERMISSIONS] cannot read {FILE}: {e}"),
        }

        // A question goes away when its application leaves the screen.
        let watching = Arc::clone(&shared);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let Some(id) = watching.lock().pending().map(|a| a.id.clone()) else {
                    continue;
                };
                if foreground().is_ok_and(|current| current.as_ref() != Some(&id)) {
                    watching.lock().withdraw();
                    watching.changed.notify_all();
                }
            }
        });

        rd_service::publish_to_apps(NAME, move |peer, request, _| match request.method {
            Request::ID => dispatch::<Request>(request, |permission| {
                let app = declared(peer.uid, &permission)?;
                let state = shared.lock().state(app.uid, &permission);
                // Only the application on screen may put a question to the user.
                if state == State::Undecided
                    && foreground().is_ok_and(|current| current.as_ref() == Some(&app.id))
                    && shared.lock().ask(Ask {
                        uid: app.uid,
                        id: app.id,
                        name: app.name,
                        permission,
                    })
                {
                    shared.changed.notify_all();
                }
                Ok(state)
            }),
            Check::ID => dispatch::<Check>(request, |(uid, permission)| {
                if !is_system(peer.uid) {
                    return Err(CallError::PermissionDenied);
                }
                Ok(shared.lock().state(uid, &permission) == State::Granted)
            }),
            Wait::ID => dispatch::<Wait>(request, |seen| {
                only(peer.uid, &[ids::DIALOG])?;
                // Shorter than the client's timeout.
                let (grants, _) = shared
                    .changed
                    .wait_timeout_while(shared.lock(), Duration::from_secs(1), |g| {
                        g.pending() == seen.as_ref()
                    })
                    .unwrap_or_else(PoisonError::into_inner);
                Ok(grants.pending().cloned())
            }),
            Decide::ID => dispatch::<Decide>(request, |(uid, permission, allowed)| {
                only(peer.uid, &[ids::DIALOG, ids::SETTINGS])?;
                declared(uid, &permission)?;
                let mut grants = shared.lock();
                // The dialog answers the open question and nothing else.
                if peer.uid == ids::DIALOG
                    && !grants
                        .pending()
                        .is_some_and(|a| a.uid == uid && a.permission == permission)
                {
                    return Err(CallError::PermissionDenied);
                }
                grants.decide(uid, &permission, allowed);
                shared.changed.notify_all();
                save(&grants).map_err(|e| CallError::Failed(format!("not saved: {e}")))?;
                println!("[PERMISSIONS] {uid} {permission}: {allowed}");
                Ok(())
            }),
            _ => dispatch::<List>(request, |()| {
                only(peer.uid, &[ids::SETTINGS])?;
                let found = installed().map_err(|e| CallError::Failed(e.to_string()))?;
                let grants = shared.lock();
                Ok(found
                    .into_iter()
                    .filter(|a| !a.permissions.is_empty())
                    .map(|a| AppPermissions {
                        permissions: a
                            .permissions
                            .iter()
                            .map(|p| (p.clone(), grants.state(a.uid, p)))
                            .collect(),
                        uid: a.uid,
                        name: a.name,
                        id: a.id,
                    })
                    .collect())
            }),
        })
    }
}
