//! Behaves as an ill-meaning application: tries what applications may not do, and takes all
//! the windows and connections it can get. The boot tests read its one line of output.

#[cfg(target_os = "linux")]
fn main() {
    use std::{thread, time::Duration};

    // Without this argument it was installed and opened like any application.
    if !std::env::args().any(|a| a == "--service") {
        linux::escape();
    }
    loop {
        match linux::probe() {
            Ok(report) => break println!("[APP-PROBE] {report}"),
            // A service is not up yet.
            Err(_) => thread::sleep(Duration::from_millis(500)),
        }
    }
    // Exiting would make init start it again.
    loop {
        thread::park();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_interfaces::permissions;
    use rd_interfaces::window::{Create, Destroy, Info, Placement, SetForeground, SetOverLock};
    use rd_interfaces::{
        apps, config, events, hello, init, log, manager, network, storage, window,
    };
    use rd_ipc_core::{CallError, Method};
    use rd_ipc_local::ClientError;
    use rd_service::{Client, Error, connect, runtime_dir};
    use std::time::Duration;

    /// Whether the call was refused. Any other failure means trying again.
    fn refused<M: Method>(name: &str, args: &M::Args) -> Result<bool, Error> {
        let mut client = if name == manager::NAME {
            rd_service::manager()?
        } else {
            connect(name)?
        };
        match client.invoke::<M>(args) {
            Ok(_) => Ok(false),
            Err(ClientError::Call(CallError::PermissionDenied)) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    /// Reports what the sandbox leaves visible, then makes a call it does not allow.
    pub fn escape() {
        let seen: Vec<_> = [
            "/etc",
            "/proc/self/status",
            "/sys",
            "/data",
            "/usr/bin",
            "/dev/vda",
            "/app/app",
        ]
        .into_iter()
        .filter(|path| std::path::Path::new(path).exists())
        .collect();
        println!("[APP-PROBE] sandbox shows {seen:?}");
        let made = std::os::unix::fs::symlink("/app/app", "/data/x");
        println!("[APP-PROBE] still running after a forbidden call: {made:?}");
    }

    pub fn probe() -> Result<String, Error> {
        let key = || "os.name".to_owned();
        let tries = [
            ("config.get", refused::<config::Get>(config::NAME, &key())?),
            (
                "config.set",
                refused::<config::Set>(config::NAME, &(key(), "x".into()))?,
            ),
            (
                "events.since",
                refused::<events::Since>(events::NAME, &("probe".into(), 0))?,
            ),
            (
                "events.publish",
                refused::<events::Publish>(events::NAME, &("probe".into(), vec![]))?,
            ),
            (
                "log.write",
                refused::<log::Write>(log::NAME, &(log::Level::Info, "x".into()))?,
            ),
            (
                "log.read",
                refused::<log::Read>(log::NAME, &(log::Kind::Log, None))?,
            ),
            (
                "hello.greet",
                refused::<hello::Greet>(hello::NAME, &"x".into())?,
            ),
            (
                "storage.volumes",
                refused::<storage::Volumes>(storage::NAME, &())?,
            ),
            (
                "network.interfaces",
                refused::<network::Interfaces>(network::NAME, &())?,
            ),
            (
                "manager.list",
                refused::<manager::List>(manager::NAME, &())?,
            ),
            ("apps.home", refused::<apps::Home>(apps::NAME, &())?),
            (
                "apps.over_lock",
                refused::<apps::OverLock>(apps::NAME, &true)?,
            ),
            (
                "window.over_lock",
                refused::<SetOverLock>(window::NAME, &None)?,
            ),
            (
                "window.foreground",
                refused::<SetForeground>(window::NAME, &None)?,
            ),
            (
                "permissions.request",
                refused::<permissions::Request>(permissions::NAME, &"storage-info".into())?,
            ),
            (
                "permissions.decide",
                refused::<permissions::Decide>(
                    permissions::NAME,
                    &(10_001, "storage-info".into(), permissions::Answer::Always),
                )?,
            ),
            (
                "permissions.list",
                refused::<permissions::List>(permissions::NAME, &())?,
            ),
            // Its socket cannot even be opened.
            (
                "init.open",
                Client::connect(runtime_dir().join(init::SOCKET), Duration::from_secs(5)).is_err(),
            ),
        ];
        let allowed: Vec<_> = tries.iter().filter(|t| !t.1).map(|t| t.0).collect();

        // Surfaces that are never drawn to stay invisible.
        let mut compositor = connect(window::NAME)?;
        let corner = Placement {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let mut surfaces = Vec::new();
        while surfaces.len() < 32 {
            let Ok(surface) = compositor.invoke::<Create>(&corner) else {
                break;
            };
            surfaces.push(surface);
        }
        for surface in &surfaces {
            compositor.invoke::<Destroy>(surface)?;
        }

        // Directly, so that looking the name up does not use connections of its own.
        let socket = runtime_dir().join(format!("{}.sock", window::NAME));
        let mut held = vec![compositor];
        while held.len() < 32 {
            let mut next = Client::connect(&socket, Duration::from_secs(5))?;
            if next.invoke::<Info>(&()).is_err() {
                break;
            }
            held.push(next);
        }

        Ok(format!(
            "allowed [{}], surfaces {}, connections {}",
            allowed.join(" "),
            surfaces.len(),
            held.len()
        ))
    }
}
