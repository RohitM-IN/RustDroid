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
        Answer, AppPermissions, Ask, Check, Choice, Decide, List, NAME, Request, Set, State,
        Status, Wait,
    };
    use rd_interfaces::{apps, ids, packages};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_service::{Error, connect, is_system};
    use std::io::{self, Write};
    use std::path::Path;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::{Duration, Instant};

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

    /// Questions go away when their application leaves the screen, and what was given for one
    /// use ends a while after. This looks for both.
    fn watch(shared: &Shared) {
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let Ok(current) = foreground() else {
                continue;
            };
            let mut grants = shared.lock();
            grants.expire(current.as_deref(), Instant::now());
            if grants
                .pending()
                .is_some_and(|a| current.as_ref() != Some(&a.id))
            {
                grants.withdraw();
                shared.changed.notify_all();
            }
        }
    }

    /// An application asks for one of its permissions, which may put a question to the user.
    fn request(shared: &Shared, uid: u32, permission: String) -> Result<State, CallError> {
        let app = declared(uid, &permission)?;
        // Only the application on screen may put a question to the user.
        let on_screen = foreground().is_ok_and(|current| current.as_ref() == Some(&app.id));
        let mut grants = shared.lock();
        if !on_screen {
            return Ok(grants.state(app.uid, &permission));
        }
        let state = grants.ask(Ask {
            uid: app.uid,
            id: app.id,
            name: app.name,
            permission,
        });
        if state == State::Asking {
            shared.changed.notify_all();
        }
        Ok(state)
    }

    /// An application looks where it stands, without asking anyone.
    fn status(shared: &Shared, uid: u32, permission: &str) -> Result<State, CallError> {
        let app = declared(uid, permission)?;
        Ok(shared.lock().state(app.uid, permission))
    }

    fn keep(grants: &Grants) -> Result<(), CallError> {
        save(grants).map_err(|e| CallError::Failed(format!("not saved: {e}")))
    }

    /// Settings changes what an application may do.
    fn set(shared: &Shared, uid: u32, permission: &str, choice: Choice) -> Result<(), CallError> {
        declared(uid, permission)?;
        let mut grants = shared.lock();
        grants.set(uid, permission, choice);
        keep(&grants)?;
        println!("[PERMISSIONS] {uid} {permission}: {choice:?}");
        Ok(())
    }

    /// The dialog waits for a question other than the one it has `seen`.
    fn wait(shared: &Shared, seen: Option<Ask>) -> Option<Ask> {
        // Shorter than the client's timeout.
        let (grants, _) = shared
            .changed
            .wait_timeout_while(shared.lock(), Duration::from_secs(1), |g| {
                g.pending() == seen.as_ref()
            })
            .unwrap_or_else(PoisonError::into_inner);
        grants.pending().cloned()
    }

    /// The user answered the open question.
    fn decide(
        shared: &Shared,
        uid: u32,
        permission: &str,
        answer: Answer,
    ) -> Result<(), CallError> {
        let mut grants = shared.lock();
        if !grants.answer(uid, permission, answer) {
            return Err(CallError::PermissionDenied);
        }
        shared.changed.notify_all();
        keep(&grants)?;
        println!("[PERMISSIONS] {uid} {permission}: {answer:?}");
        Ok(())
    }

    /// Every application that asks for anything, and where it stands. For Settings.
    fn list(shared: &Shared) -> Result<Vec<AppPermissions>, CallError> {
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
                icon: a.icon,
                id: a.id,
            })
            .collect())
    }

    /// What was decided before the last restart.
    fn load(shared: &Shared) {
        match std::fs::read_to_string(FILE) {
            Ok(text) => *shared.lock() = Grants::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => println!("[PERMISSIONS] cannot read {FILE}: {e}"),
        }
    }

    pub fn run() -> io::Result<()> {
        let shared = Arc::new(Shared::default());
        load(&shared);
        let watching = Arc::clone(&shared);
        std::thread::spawn(move || watch(&watching));

        // Who may call what is checked here; what each call does is above.
        rd_service::publish_to_apps(NAME, move |peer, call, _| match call.method {
            Request::ID => dispatch::<Request>(call, |p| request(&shared, peer.uid, p)),
            Status::ID => dispatch::<Status>(call, |p| status(&shared, peer.uid, &p)),
            Check::ID => dispatch::<Check>(call, |(uid, permission)| {
                if !is_system(peer.uid) {
                    return Err(CallError::PermissionDenied);
                }
                Ok(shared.lock().granted(uid, &permission))
            }),
            Set::ID => dispatch::<Set>(call, |(uid, permission, choice)| {
                only(peer.uid, &[ids::SETTINGS])?;
                set(&shared, uid, &permission, choice)
            }),
            Wait::ID => dispatch::<Wait>(call, |seen| {
                only(peer.uid, &[ids::DIALOG])?;
                Ok(wait(&shared, seen))
            }),
            Decide::ID => dispatch::<Decide>(call, |(uid, permission, answer)| {
                only(peer.uid, &[ids::DIALOG])?;
                decide(&shared, uid, &permission, answer)
            }),
            _ => dispatch::<List>(call, |()| {
                only(peer.uid, &[ids::SETTINGS])?;
                list(&shared)
            }),
        })
    }
}
