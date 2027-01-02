//! Keeps services running and stops them on shutdown.

use crate::config::ServiceSpec;
use rd_interfaces::ids;
use rd_interfaces::log::Exit;
use rd_platform_api::{ChildExit, ExitReason, Launch, Platform};
use std::collections::{BTreeMap, BTreeSet};
use std::thread;
use std::time::{Duration, Instant};

const MAX_DELAY: Duration = Duration::from_secs(30);
/// Starts an installed application, or a service that names a profile, confined.
const SANDBOX: &str = "/usr/bin/rd-sandbox";
/// Starts a program in groups besides its own.
const RUN_AS: &str = "/usr/bin/rd-run-as";
/// Where application user IDs start.
const FIRST_APP: u32 = 10_000;
/// Primary group of unprivileged services.
pub const SERVICE_GROUP: u32 = 900;
/// A service that ran this long is no longer considered to be crash looping.
const STABLE_AFTER: Duration = Duration::from_secs(60);
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// 1 s, doubling with each consecutive failure up to 30 s.
fn restart_delay(failures: u32) -> Duration {
    Duration::from_secs(1u64 << failures.min(5)).min(MAX_DELAY)
}

enum State {
    Running { pid: u32, since: Instant },
    Waiting { until: Instant },
}

struct Service {
    spec: ServiceSpec,
    state: State,
    failures: u32,
}

pub struct Supervisor<P> {
    platform: P,
    services: Vec<Service>,
    /// Running applications by ID, as process and user. Unlike services, they are not restarted.
    apps: BTreeMap<String, (u32, u32)>,
    /// Applications told to stop, whose end is therefore no crash.
    stopped: BTreeSet<u32>,
    /// What ended when it should not have, until taken.
    crashes: Vec<Exit>,
}

impl<P: Platform> Supervisor<P> {
    /// `specs` must already be in start order.
    pub fn new(platform: P, specs: Vec<ServiceSpec>, now: Instant) -> Self {
        let services = specs
            .into_iter()
            .map(|spec| Service {
                spec,
                state: State::Waiting { until: now },
                failures: 0,
            })
            .collect();
        Self {
            platform,
            services,
            apps: BTreeMap::new(),
            stopped: BTreeSet::new(),
            crashes: Vec::new(),
        }
    }

    /// Records exits, then starts whatever is due.
    pub fn tick(&mut self, now: Instant) {
        self.record_exits(now);
        self.start_due(now);
    }

    /// Notices what has ended. A service is scheduled to start again; an application is not.
    fn record_exits(&mut self, now: Instant) {
        for exit in self.platform.reap() {
            if self.record_app_exit(exit) {
                continue;
            }
            // Anything not found here is an adopted orphan; reaping it was enough.
            let Some(service) = self
                .services
                .iter_mut()
                .find(|s| matches!(s.state, State::Running { pid, .. } if pid == exit.pid))
            else {
                continue;
            };
            if let State::Running { since, .. } = service.state
                && now.duration_since(since) >= STABLE_AFTER
            {
                service.failures = 0;
            }
            // A service is never meant to end, whatever it says on the way out.
            self.crashes
                .push(crash(&service.spec.name, service.spec.uid, exit));
            schedule(service, &format!("exited ({:?})", exit.reason), now);
        }
    }

    /// Forgets an application that has ended. Says whether it was one.
    fn record_app_exit(&mut self, exit: ChildExit) -> bool {
        let ended = self.apps.iter().find(|(_, app)| app.0 == exit.pid);
        let Some((id, uid)) = ended.map(|(id, app)| (id.clone(), app.1)) else {
            return false;
        };
        self.apps.remove(&id);
        println!("[SUPERVISOR] {id} exited ({:?})", exit.reason);
        if !self.stopped.remove(&exit.pid) && exit.reason != ExitReason::Code(0) {
            self.crashes.push(crash(&id, uid, exit));
        }
        true
    }

    /// The crashes seen since the last call.
    pub fn take_crashes(&mut self) -> Vec<Exit> {
        std::mem::take(&mut self.crashes)
    }

    /// Starts every service whose time to start has come.
    fn start_due(&mut self, now: Instant) {
        for service in &mut self.services {
            if !matches!(service.state, State::Waiting { until } if until <= now) {
                continue;
            }
            let spec = &service.spec;
            // Root keeps its group, and applications and the browser get their own, so that only
            // system services share one.
            let gid = match spec.uid {
                0 => 0,
                uid if uid >= FIRST_APP || uid == ids::BROWSER => uid,
                _ => SERVICE_GROUP,
            };
            // Granted on every start: a device may appear, or be recreated, after boot.
            for device in &spec.devices {
                if let Err(e) = self.platform.grant_device(device, spec.uid, gid) {
                    println!("[SUPERVISOR] {}: cannot grant {device}: {e}", spec.name);
                }
            }
            let mut launch = Launch {
                program: spec.exec.clone(),
                args: spec.args.clone(),
                uid: spec.uid,
                gid,
            };
            if spec.network_admin || spec.clock_admin {
                launch.args.extend([spec.uid.to_string(), gid.to_string()]);
                (launch.uid, launch.gid) = (0, 0);
            }
            let shared = spec.shared_files && spec.uid != 0;
            if let Some(profile) = &spec.sandbox {
                launch = confined(launch, profile, shared.then_some(ids::SHARED_FILES));
            } else if shared {
                launch = run_as(launch, ids::SHARED_FILES);
            }
            match self.platform.spawn(&launch) {
                Ok(pid) => {
                    println!(
                        "[SUPERVISOR] Started {} (PID {pid}, uid {})",
                        service.spec.name, service.spec.uid
                    );
                    service.state = State::Running { pid, since: now };
                }
                Err(e) => schedule(service, &format!("failed to start: {e}"), now),
            }
        }
    }

    /// Starts an application, unless it is running already. The sandbox starts as root, confines
    /// itself to the application's user, and then becomes the application.
    pub fn start_app(&mut self, id: &str, uid: u32) -> std::io::Result<()> {
        if !self.apps.contains_key(id) {
            let launch = Launch {
                program: SANDBOX.into(),
                args: vec![id.into(), uid.to_string()],
                uid: 0,
                gid: 0,
            };
            let pid = self.platform.spawn(&launch)?;
            println!("[SUPERVISOR] Started {id} (PID {pid}, uid {uid})");
            self.apps.insert(id.into(), (pid, uid));
        }
        Ok(())
    }

    /// Ends an application at once. It is forgotten when its exit is collected.
    pub fn stop_app(&mut self, id: &str) -> std::io::Result<()> {
        match self.apps.get(id) {
            Some(&(pid, _)) => {
                self.platform.kill(pid)?;
                self.stopped.insert(pid);
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub fn running_apps(&self) -> Vec<String> {
        self.apps.keys().cloned().collect()
    }

    /// Stops services in reverse start order, forcing any that do not exit in time.
    pub fn stop_all(&mut self) {
        for &(pid, _) in self.apps.values() {
            if let Err(e) = self.platform.kill(pid) {
                println!("[ERROR] Cannot kill PID {pid}: {e}");
            }
        }
        let mut running: Vec<u32> = self
            .services
            .iter()
            .rev()
            .filter_map(|s| match s.state {
                State::Running { pid, .. } => Some(pid),
                State::Waiting { .. } => None,
            })
            .collect();
        for &pid in &running {
            if let Err(e) = self.platform.terminate(pid) {
                println!("[ERROR] Cannot terminate PID {pid}: {e}");
            }
        }
        let deadline = Instant::now() + STOP_TIMEOUT;
        while !running.is_empty() && Instant::now() < deadline {
            for exit in self.platform.reap() {
                running.retain(|&pid| pid != exit.pid);
            }
            thread::sleep(Duration::from_millis(20));
        }
        for pid in running {
            println!("[SUPERVISOR] Killing PID {pid}");
            if let Err(e) = self.platform.kill(pid) {
                println!("[ERROR] Cannot kill PID {pid}: {e}");
            }
        }
        self.platform.reap();
    }

    pub fn platform(&self) -> &P {
        &self.platform
    }
}

fn crash(name: &str, uid: u32, exit: ChildExit) -> Exit {
    Exit {
        name: name.into(),
        pid: exit.pid,
        uid,
        reason: format!("{:?}", exit.reason),
    }
}

fn schedule(service: &mut Service, what: &str, now: Instant) {
    let delay = restart_delay(service.failures);
    service.failures = service.failures.saturating_add(1);
    service.state = State::Waiting { until: now + delay };
    println!(
        "[SUPERVISOR] {} {what}; restarting in {}s",
        service.spec.name,
        delay.as_secs()
    );
}

/// The same program, shut in by `rd-sandbox` as `profile` says, in `group` too if given.
fn confined(launch: Launch, profile: &str, group: Option<u32>) -> Launch {
    let mut args = vec![
        "--service".into(),
        profile.to_owned(),
        launch.uid.to_string(),
        launch.gid.to_string(),
        group.map_or_else(|| "-".into(), |group| group.to_string()),
        launch.program,
    ];
    args.extend(launch.args);
    Launch {
        program: SANDBOX.into(),
        args,
        uid: 0,
        gid: 0,
    }
}

/// The same program, started by way of `rd-run-as` so that it is in `group` too.
fn run_as(launch: Launch, group: u32) -> Launch {
    let mut args = vec![
        launch.uid.to_string(),
        launch.gid.to_string(),
        group.to_string(),
        launch.program,
    ];
    args.extend(launch.args);
    Launch {
        program: RUN_AS.into(),
        args,
        uid: 0,
        gid: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_platform_api::PowerAction;
    use std::cell::RefCell;
    use std::io;

    #[derive(Default)]
    struct Fake {
        spawned: RefCell<u32>,
        last: RefCell<Option<Launch>>,
        exits: RefCell<Vec<ChildExit>>,
        killed: RefCell<Vec<u32>>,
    }

    impl Fake {
        fn exit(&self, pid: u32) {
            let reason = ExitReason::Code(1);
            self.exits.borrow_mut().push(ChildExit { pid, reason });
        }
    }

    impl Platform for Fake {
        fn mount_essential_filesystems(&self) -> io::Result<()> {
            Ok(())
        }
        fn grant_device(&self, _: &str, _: u32, _: u32) -> io::Result<()> {
            Ok(())
        }
        fn create_directory(&self, _: &str, _: u32, _: u32, _: u32) -> io::Result<()> {
            Ok(())
        }
        fn mount_data(&self, _: &str, _: &str) -> io::Result<bool> {
            Ok(false)
        }
        fn allow_programs(&self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn unmount(&self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn spawn(&self, launch: &Launch) -> io::Result<u32> {
            *self.last.borrow_mut() = Some(launch.clone());
            *self.spawned.borrow_mut() += 1;
            Ok(*self.spawned.borrow())
        }
        fn reap(&self) -> Vec<ChildExit> {
            self.exits.take()
        }
        fn terminate(&self, pid: u32) -> io::Result<()> {
            self.exit(pid);
            Ok(())
        }
        fn kill(&self, pid: u32) -> io::Result<()> {
            self.killed.borrow_mut().push(pid);
            Ok(())
        }
        fn power(&self, _: PowerAction) -> io::Result<()> {
            Ok(())
        }
    }

    fn supervisor(now: Instant) -> Supervisor<Fake> {
        let spec = toml::from_str("name='a'\nexec='/a'\nuid=1").unwrap();
        Supervisor::new(Fake::default(), vec![spec], now)
    }

    #[test]
    fn a_service_with_shared_files_is_started_in_their_group() {
        let spec = "name='a'\nexec='/a'\nuid=1\nargs=['-v']\nshared_files=true";
        let now = Instant::now();
        let mut s = Supervisor::new(Fake::default(), vec![toml::from_str(spec).unwrap()], now);
        s.tick(now);
        let launch = s.platform.last.take().unwrap();
        assert_eq!((launch.program.as_str(), launch.uid), (RUN_AS, 0));
        let group = ids::SHARED_FILES.to_string();
        assert_eq!(launch.args, ["1", "900", group.as_str(), "/a", "-v"]);
    }

    #[test]
    fn the_browser_is_not_in_the_services_group() {
        let spec = "name='a'\nexec='/a'\nuid=925";
        let now = Instant::now();
        let mut s = Supervisor::new(Fake::default(), vec![toml::from_str(spec).unwrap()], now);
        s.tick(now);
        assert_eq!(s.platform.last.take().unwrap().gid, ids::BROWSER);
    }

    #[test]
    fn a_service_with_a_profile_is_started_in_the_sandbox() {
        let spec = "name='a'\nexec='/a'\nuid=1\nsandbox='mediad'\nshared_files=true";
        let now = Instant::now();
        let mut s = Supervisor::new(Fake::default(), vec![toml::from_str(spec).unwrap()], now);
        s.tick(now);
        let launch = s.platform.last.take().unwrap();
        assert_eq!((launch.program.as_str(), launch.uid), (SANDBOX, 0));
        let group = ids::SHARED_FILES.to_string();
        assert_eq!(
            launch.args,
            ["--service", "mediad", "1", "900", group.as_str(), "/a"]
        );
    }

    #[test]
    fn crash_loops_back_off_and_stable_runs_reset() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut s = supervisor(start);
        let spawned = |s: &Supervisor<Fake>| *s.platform.spawned.borrow();
        s.tick(at(0));

        // First failure waits 1 s, the second 2 s.
        s.platform.exit(1);
        s.tick(at(0));
        assert_eq!(spawned(&s), 1);
        s.tick(at(1));
        assert_eq!(spawned(&s), 2);
        s.platform.exit(2);
        s.tick(at(1));
        s.tick(at(2));
        assert_eq!(spawned(&s), 2);
        s.tick(at(3));
        assert_eq!(spawned(&s), 3);

        // After a stable run the delay is back to 1 s.
        s.platform.exit(3);
        s.tick(at(100));
        s.tick(at(101));
        assert_eq!(spawned(&s), 4);
        assert_eq!(restart_delay(40), MAX_DELAY);
    }

    #[test]
    fn orphans_are_ignored_and_stop_does_not_kill_cooperative_services() {
        let now = Instant::now();
        let mut s = supervisor(now);
        s.tick(now);
        s.platform.exit(99);
        s.tick(now + Duration::from_secs(5));
        assert_eq!(*s.platform.spawned.borrow(), 1);
        s.stop_all();
        assert!(s.platform.killed.borrow().is_empty());
        // Ending because init asked is no crash.
        assert!(s.take_crashes().is_empty());
    }

    #[test]
    fn crashes_are_told_apart_from_requested_and_clean_ends() {
        let now = Instant::now();
        let mut s = supervisor(now);
        s.tick(now);
        s.platform.exit(1);
        s.tick(now);
        let names = |s: &mut Supervisor<Fake>| -> Vec<String> {
            s.take_crashes().into_iter().map(|c| c.name).collect()
        };
        assert_eq!(names(&mut s), ["a"]);

        s.start_app("crashes", 10_100).unwrap();
        s.platform.exit(2);
        s.start_app("stopped", 10_101).unwrap();
        s.stop_app("stopped").unwrap();
        s.platform.exit(3);
        s.start_app("closes", 10_102).unwrap();
        let reason = ExitReason::Code(0);
        s.platform
            .exits
            .borrow_mut()
            .push(ChildExit { pid: 4, reason });
        s.tick(now);
        assert_eq!(names(&mut s), ["crashes"]);
        assert!(s.running_apps().is_empty());
    }
}
