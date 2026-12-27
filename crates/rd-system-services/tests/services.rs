//! The system services running together.

#![cfg(target_os = "linux")]

use rd_interfaces::{config, events, log, manager};
use rd_service::{connect, manager as manager_client};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

struct Daemon(Child);

impl Daemon {
    fn start(binary: &str) -> Self {
        Self(Command::new(binary).spawn().unwrap())
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn eventually<T>(what: &str, mut attempt: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = attempt() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn registered() -> Option<Vec<String>> {
    manager_client().ok()?.invoke::<manager::List>(&()).ok()
}

/// One test, because it sets the process-wide runtime directory.
#[test]
fn services_are_discovered_called_and_recovered() {
    let dir = env::temp_dir().join(format!("rd-services-{}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    // The children and `rd_service` read this. Setting it in-process would need `unsafe`,
    // so the test re-runs itself with the variable set.
    if env::var_os("RD_RUNTIME_DIR").is_none() {
        let status = Command::new(env::current_exe().unwrap())
            .env("RD_RUNTIME_DIR", &dir)
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let both = vec![config::NAME.to_owned(), events::NAME.to_owned()];
    let manager_daemon = Daemon::start(env!("CARGO_BIN_EXE_rd-servicemanager"));
    let _config = Daemon::start(env!("CARGO_BIN_EXE_rd-configd"));
    let events_daemon = Daemon::start(env!("CARGO_BIN_EXE_rd-eventd"));
    eventually("registration", || (registered()? == both).then_some(()));

    let mut client = connect(config::NAME).unwrap();
    client
        .invoke::<config::Set>(&("a".into(), "1".into()))
        .unwrap();
    assert_eq!(
        client.invoke::<config::Get>(&"a".into()).unwrap(),
        Some("1".into())
    );

    let mut bus = connect(events::NAME).unwrap();
    let sequence = bus
        .invoke::<events::Publish>(&("t".into(), vec![5]))
        .unwrap();
    let seen = bus.invoke::<events::Since>(&("t".into(), 0)).unwrap();
    assert_eq!((seen[0].sequence, &seen[0].payload), (sequence, &vec![5]));

    drop(events_daemon);
    eventually("dead service removed", || {
        (registered()? == [config::NAME]).then_some(())
    });

    drop(manager_daemon);
    let _manager = Daemon::start(env!("CARGO_BIN_EXE_rd-servicemanager"));
    eventually("re-registration", || {
        (registered()? == [config::NAME]).then_some(())
    });
    let _log = Daemon::start(env!("CARGO_BIN_EXE_rd-logd"));
    let mut logger = eventually("log registration", || connect(log::NAME).ok());
    let record = (log::Level::Warn, "kept\n".to_owned());
    logger.invoke::<log::Write>(&record).unwrap();
    let page = logger.invoke::<log::Read>(&(log::Kind::Log, None)).unwrap();
    assert_eq!(page[0].message, "kept ");
    let _ = fs::remove_dir_all(env::var_os("RD_RUNTIME_DIR").unwrap());
}
