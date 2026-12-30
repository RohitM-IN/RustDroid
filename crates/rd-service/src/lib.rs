//! What a RustDroid service needs: publish itself, find others, write to the log.
#![cfg(target_os = "linux")]

use rd_interfaces::ids;
use rd_interfaces::log::{self, Level};
use rd_interfaces::manager::{self, Lookup, Register, Registration};
use rd_ipc_core::{CallError, Method, Request};
use rd_ipc_local::{AppLimits, Limits, Peer, Server};
pub use rd_ipc_local::{Changes, Client, ClientError, Subscription};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::Duration;
use std::{env, error, fmt, fs, io, thread};

const TIMEOUT: Duration = Duration::from_secs(5);
/// How often a service re-registers, which restores it after a service manager restart.
const REGISTER_INTERVAL: Duration = Duration::from_secs(1);

/// The directory holding service sockets. `RD_RUNTIME_DIR` overrides it for tests.
pub fn runtime_dir() -> PathBuf {
    env::var_os("RD_RUNTIME_DIR").map_or_else(|| "/run/rd".into(), PathBuf::from)
}

#[derive(Debug)]
pub enum Error {
    NotRegistered,
    Io(io::Error),
    Ipc(ClientError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegistered => f.write_str("service is not registered"),
            Self::Io(e) => e.fmt(f),
            Self::Ipc(e) => e.fmt(f),
        }
    }
}

impl error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<ClientError> for Error {
    fn from(e: ClientError) -> Self {
        Self::Ipc(e)
    }
}

/// Connects to the service manager.
pub fn manager() -> Result<Client, Error> {
    Ok(Client::connect(
        runtime_dir().join(manager::SOCKET),
        TIMEOUT,
    )?)
}

/// Looks up a service by name and connects to it.
pub fn connect(name: &str) -> Result<Client, Error> {
    let socket = manager()?
        .invoke::<Lookup>(&name.to_owned())?
        .ok_or(Error::NotRegistered)?;
    Ok(Client::connect(runtime_dir().join(socket), TIMEOUT)?)
}

/// Binds a socket in the runtime directory, open to every user. Handlers authorize by [`Peer`].
pub fn bind(socket: &str) -> io::Result<Server> {
    let dir = runtime_dir();
    fs::create_dir_all(&dir)?;
    let limits = Limits {
        apps: Some(AppLimits {
            first_uid: ids::FIRST_APP,
            per_user: 8,
            total: 32,
        }),
        ..Limits::default()
    };
    Server::bind(dir.join(socket), 0o666, limits)
}

/// Whether a caller is part of the system: a system user, or in tests the service's own.
pub fn is_system(uid: u32) -> bool {
    let own = fs::metadata("/proc/self").is_ok_and(|me| me.uid() == uid);
    ids::is_system(uid) || own
}

/// Registers `name` with the service manager, then serves it forever. Applications are refused;
/// see [`publish_to_apps`].
pub fn publish<H>(name: &str, handler: H) -> io::Result<()>
where
    H: Fn(Peer, &Request) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
{
    publish_to_apps(name, move |peer, request, _| {
        if !is_system(peer.uid) {
            return Err(CallError::PermissionDenied);
        }
        handler(peer, request)
    })
}

/// Like [`publish`], for a service that applications use too. The handler takes the files sent
/// with a request, and must itself decide what an application may do.
pub fn publish_to_apps<H>(name: &str, handler: H) -> io::Result<()>
where
    H: Fn(Peer, &Request, Vec<OwnedFd>) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
{
    let registration = registration(name);
    let server = bind(&registration.socket)?;
    serve(registration, server, handler)
}

/// Like [`publish_to_apps`], for a service whose `M` subscribes to `changes`. The handler is
/// asked first, and refusing there refuses the subscription.
pub fn publish_watched<M, H>(name: &str, changes: Changes, handler: H) -> io::Result<()>
where
    M: Method<Args = (), Reply = u64>,
    H: Fn(Peer, &Request, Vec<OwnedFd>) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
{
    let registration = registration(name);
    let server = bind(&registration.socket)?.announce::<M>(changes);
    serve(registration, server, handler)
}

fn registration(name: &str) -> Registration {
    Registration {
        name: name.into(),
        socket: format!("{name}.sock"),
    }
}

fn serve<H>(registration: Registration, server: Server, handler: H) -> io::Result<()>
where
    H: Fn(Peer, &Request, Vec<OwnedFd>) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
{
    thread::spawn(move || keep_registered(&registration));
    server.serve_with_files(handler)
}

/// A subscription to a service that is made again whenever it is lost.
pub struct Watch<M> {
    subscription: Option<Subscription>,
    method: std::marker::PhantomData<M>,
}

impl<M: Method<Args = (), Reply = u64>> Watch<M> {
    pub const fn new() -> Self {
        Self {
            subscription: None,
            method: std::marker::PhantomData,
        }
    }

    /// The service's version, without waiting once subscribed. It differs after every change.
    /// `None` if the service cannot be reached or refuses.
    pub fn version(&mut self) -> Option<u64> {
        if let Some(subscription) = &mut self.subscription
            && subscription.changed().is_ok()
        {
            return Some(subscription.version());
        }
        let subscribed = connect(M::INTERFACE)
            .ok()
            .and_then(|client| client.subscribe::<M>().ok());
        self.subscription = subscribed;
        self.subscription.as_ref().map(Subscription::version)
    }
}

impl<M: Method<Args = (), Reply = u64>> Default for Watch<M> {
    fn default() -> Self {
        Self::new()
    }
}

const QUICK_RETRIES: u32 = 20;

fn keep_registered(registration: &Registration) -> ! {
    let mut failures = 0u32;
    loop {
        let result =
            manager().and_then(|mut m| m.invoke::<Register>(registration).map_err(Error::from));
        match result {
            Ok(()) => failures = 0,
            Err(error) => {
                failures = failures.saturating_add(1);
                // Once per outage. The first misses are normal while the manager starts.
                if failures == QUICK_RETRIES + 3 {
                    println!("[IPC] cannot register {}: {error}", registration.name);
                }
            }
        }
        // At boot the manager is about to appear, so the first tries come close together.
        thread::sleep(if (1..=QUICK_RETRIES).contains(&failures) {
            Duration::from_millis(50)
        } else {
            REGISTER_INTERVAL
        });
    }
}

/// Sends a record to the log service, or to standard error if that is not reachable.
pub fn log(level: Level, message: &str) {
    let sent = connect(log::NAME).and_then(|mut client| {
        client
            .invoke::<log::Write>(&(level, message.to_owned()))
            .map_err(Error::from)
    });
    if sent.is_err() {
        println!("[{level:?}] {message}");
    }
}

/// Whether the process `pid` is in `group` besides its own, as an application let into the
/// shared folder is in that folder's group.
pub fn in_group(pid: i32, group: u32) -> bool {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let groups = status.lines().find_map(|line| line.strip_prefix("Groups:"));
    let group = group.to_string();
    groups.is_some_and(|groups| groups.split_whitespace().any(|it| it == group))
}
