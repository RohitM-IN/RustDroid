//! What the application manager asks of other services.

use crate::apps::Apps;
use rd_interfaces::apps::system_uid;
use rd_interfaces::config::{self, DefaultApp};
use rd_interfaces::window::{SetForeground, SetOverLock};
use rd_interfaces::{init, packages, time, window};
use rd_ipc_local::Client;
use rd_service::{Error, connect, runtime_dir};
use std::time::{Duration, Instant};

pub(super) fn init_process() -> Result<Client, Error> {
    let socket = runtime_dir().join(init::SOCKET);
    Ok(Client::connect(socket, Duration::from_secs(5))?)
}

pub(super) fn installed() -> Result<Vec<packages::Installed>, Error> {
    Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
}

pub(super) fn default_apps() -> Result<Vec<DefaultApp>, Error> {
    let key = config::DEFAULT_APPS.to_owned();
    let kept = connect(config::NAME)?.invoke::<config::Get>(&key)?;
    Ok(DefaultApp::read(&kept.unwrap_or_default()))
}

pub(super) fn keep_default_apps(all: &[DefaultApp]) -> Result<(), Error> {
    let args = (config::DEFAULT_APPS.to_owned(), DefaultApp::write(all));
    connect(config::NAME)?.invoke::<config::Set>(&args)?;
    Ok(())
}

pub(super) fn show(apps: &Apps) -> Result<(), Error> {
    connect(window::NAME)?.invoke::<SetForeground>(&apps.foreground_uid())?;
    Ok(())
}

pub(super) fn over_lock(uid: Option<u32>) -> Result<(), Error> {
    connect(window::NAME)?.invoke::<SetOverLock>(&uid)?;
    Ok(())
}

/// So that a force stopped application is not opened again by itself.
pub(super) fn cancel_alarms(id: &str) {
    let cancelled =
        connect(time::NAME).and_then(|mut t| Ok(t.invoke::<time::CancelAll>(&id.to_owned())?));
    if let Err(error) = cancelled {
        println!("[APPS] cannot cancel the alarms of {id}: {error}");
    }
}

pub(super) fn open(apps: &mut Apps, id: &str) -> Result<(), Error> {
    let uid = if let Some(uid) = system_uid(id) {
        uid
    } else {
        // Starts it, or finds it running. Init refuses what is not installed.
        init_process()?.invoke::<init::Start>(&id.to_owned())?
    };
    apps.open(id, uid, Instant::now());
    show(apps)
}

/// Starts it, or finds it running, without showing it.
pub(super) fn work(apps: &mut Apps, id: &str) -> Result<(), Error> {
    if system_uid(id).is_none() {
        let uid = init_process()?.invoke::<init::Start>(&id.to_owned())?;
        apps.work(id, uid, Instant::now());
    }
    Ok(())
}

/// Catches up with applications that exited or were removed, and with a new compositor.
pub(super) fn tick(apps: &mut Apps) -> Result<(), Error> {
    let running = init_process()?.invoke::<init::Running>(&())?;
    let installed: Vec<_> = installed()?.into_iter().map(|a| a.id).collect();
    for id in apps.reconcile(&running, &installed, Instant::now()) {
        init_process()?.invoke::<init::Stop>(&id)?;
    }
    show(apps)
}
