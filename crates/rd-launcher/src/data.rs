//! What the home screen shows, asked of the system.

use crate::menu::arranged;
use crate::ribbon::Home;
use rd_interfaces::{apps, config, network, storage};
use rd_service::{Error, connect};
use rd_ui::theme;

/// The dock as the user has arranged it; empty if they have not.
fn dock() -> String {
    let found =
        connect(config::NAME).and_then(|mut c| Ok(c.invoke::<config::Get>(&config::DOCK.into())?));
    found.ok().flatten().unwrap_or_default()
}

/// Brings the time and look up to date, which is all that changes by the second.
pub fn tick(home: &mut Home) -> Result<(), Error> {
    (home.time, home.date) = rd_ui::time::now(rd_ui::time::offset());
    home.theme = theme::current()?;
    Ok(())
}

pub fn read() -> Result<Home, Error> {
    let (time, date) = rd_ui::time::now(rd_ui::time::offset());
    // The summaries are optional: the home screen works without their services.
    let online = connect(network::NAME)
        .and_then(|mut c| Ok(c.invoke::<network::Interfaces>(&())?))
        .ok()
        .map(|found| found.iter().any(|i| i.up && i.name != "lo"));
    let free_mib = connect(storage::NAME)
        .and_then(|mut c| Ok(c.invoke::<storage::Volumes>(&())?))
        .ok()
        .and_then(|volumes| volumes.into_iter().find(|v| v.mount_point == "/data"))
        .map(|v| v.available_bytes >> 20);
    // Empty while the application manager is starting; read again when idle.
    let apps = connect(apps::NAME)
        .and_then(|mut c| Ok(c.invoke::<apps::List>(&())?))
        .unwrap_or_default();
    Ok(Home {
        theme: theme::current()?,
        time,
        date,
        online,
        free_mib,
        apps: arranged(apps, &dock()),
    })
}
