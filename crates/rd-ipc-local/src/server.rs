//! Listening for calls, limiting connections and saying who is calling.

use crate::Changes;
use crate::files::Receiver;
use crate::peek::{Waiting, peek};
use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
use rd_ipc_core::{CallError, FrameError, Message, Method, Request, Response, encode_body};
use rd_ipc_core::{read_message, write_message};
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{fs, thread};

/// The connecting process, as reported by the kernel when it connected.
/// This, not anything the peer sends, is what authorization must use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub pid: i32,
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Further connections are closed immediately.
    pub connections: usize,
    /// Of which one user may hold this many.
    pub per_user: usize,
    /// Limits on users who are applications, if any are.
    pub apps: Option<AppLimits>,
    /// A connection that stalls this long, reading or writing, is closed.
    pub idle_timeout: Duration,
}

#[derive(Debug, Clone, Copy)]
pub struct AppLimits {
    /// Users from this ID upwards are applications.
    pub first_uid: u32,
    /// Connections one application may hold.
    pub per_user: usize,
    /// Connections all applications may hold together. The rest stay free for the system.
    pub total: usize,
}

impl Limits {
    /// Whether a user may open one more connection, given those open now.
    fn admit(&self, open: &HashMap<u32, usize>, uid: u32) -> bool {
        let total: usize = open.values().sum();
        let own = open.get(&uid).copied().unwrap_or(0);
        let app_room = self
            .apps
            .filter(|apps| uid >= apps.first_uid)
            .is_none_or(|apps| {
                let held: usize = open
                    .iter()
                    .filter(|&(&user, _)| user >= apps.first_uid)
                    .map(|(_, count)| count)
                    .sum();
                own < apps.per_user && held < apps.total
            });
        total < self.connections && own < self.per_user && app_room
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 64,
            per_user: 16,
            apps: None,
            idle_timeout: Duration::from_secs(30),
        }
    }
}

pub struct Server {
    listener: UnixListener,
    limits: Limits,
    announced: Option<Announced>,
}

/// The method that subscribes, and what its subscribers are told.
#[derive(Clone)]
struct Announced {
    interface: &'static str,
    method: u16,
    changes: Changes,
}

/// How often a quiet subscription is checked for a subscriber that has gone.
const LOOK: Duration = Duration::from_secs(5);

impl Server {
    /// Listens on `path`, replacing a socket left behind by a dead server.
    /// `mode` sets who may connect: connecting needs write permission.
    pub fn bind(path: impl AsRef<Path>, mode: u32, limits: Limits) -> io::Result<Self> {
        let path = path.as_ref();
        remove_stale_socket(path)?;
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
        Ok(Self {
            listener,
            limits,
            announced: None,
        })
    }

    /// Makes `M` a subscription. Once the handler has allowed such a call, the connection is
    /// given the version now and again after each change, until the caller closes it.
    pub fn announce<M: Method<Args = (), Reply = u64>>(mut self, changes: Changes) -> Self {
        self.announced = Some(Announced {
            interface: M::INTERFACE,
            method: M::ID,
            changes,
        });
        self
    }

    /// Serves forever, with one thread per connection. Files sent by callers are closed.
    pub fn serve<H>(self, handler: H) -> !
    where
        H: Fn(Peer, &Request) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
    {
        self.serve_with_files(move |peer, request, _| handler(peer, request))
    }

    /// Like [`Server::serve`], for a handler that takes the files sent with a request.
    pub fn serve_with_files<H>(self, handler: H) -> !
    where
        H: Fn(Peer, &Request, Vec<OwnedFd>) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
    {
        let handler = Arc::new(handler);
        let active = Arc::new(Mutex::new(HashMap::new()));
        loop {
            let stream = match self.listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) => {
                    println!("[IPC] accept failed: {error}");
                    // Running out of descriptors would otherwise spin.
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            let peer = match peer_of(&stream) {
                Ok(peer) => peer,
                Err(error) => {
                    println!("[IPC] cannot identify a caller: {error}");
                    continue;
                }
            };
            let Some(slot) = Slot::take(&active, peer.uid, self.limits) else {
                continue;
            };
            let handler = Arc::clone(&handler);
            let timeout = self.limits.idle_timeout;
            let announced = self.announced.clone();
            let spawned = thread::Builder::new().spawn(move || {
                let _slot = slot;
                match serve_connection(stream, peer, timeout, announced, handler.as_ref()) {
                    // A connection left idle is closed as a matter of course.
                    Err(FrameError::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
                    Err(error) => println!("[IPC] connection closed: {error}"),
                    Ok(()) => {}
                }
            });
            if let Err(error) = spawned {
                println!("[IPC] cannot start a connection thread: {error}");
            }
        }
    }
}

/// Open connections by user ID.
type Active = Arc<Mutex<HashMap<u32, usize>>>;

/// One counted connection, released on drop.
struct Slot(Active, u32);

impl Slot {
    fn take(active: &Active, uid: u32, limits: Limits) -> Option<Self> {
        let mut counts = active.lock().unwrap_or_else(PoisonError::into_inner);
        if !limits.admit(&counts, uid) {
            return None;
        }
        let own = counts.get(&uid).copied().unwrap_or(0);
        counts.insert(uid, own + 1);
        Some(Self(Arc::clone(active), uid))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut counts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = counts.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.1);
            }
        }
    }
}

fn peer_of(stream: &UnixStream) -> io::Result<Peer> {
    let credentials = getsockopt(stream, PeerCredentials)?;
    Ok(Peer {
        pid: credentials.pid(),
        uid: credentials.uid(),
        gid: credentials.gid(),
    })
}

fn remove_stale_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        // Never delete something that is not a socket.
        Ok(meta) if !meta.file_type().is_socket() => Err(ErrorKind::AlreadyExists.into()),
        Ok(_) => match UnixStream::connect(path) {
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(path),
            Err(e) => Err(e),
            Ok(_) => Err(ErrorKind::AddrInUse.into()),
        },
    }
}

fn serve_connection<H>(
    stream: UnixStream,
    peer: Peer,
    timeout: Duration,
    announced: Option<Announced>,
    handler: &H,
) -> Result<(), FrameError>
where
    H: Fn(Peer, &Request, Vec<OwnedFd>) -> Result<Vec<u8>, CallError>,
{
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let mut reader = Receiver {
        stream: &stream,
        files: Vec::new(),
    };
    while let Some(message) = read_message(&mut reader)? {
        let Message::Request(request) = message else {
            return Err(io::Error::new(ErrorKind::InvalidData, "peer sent a response").into());
        };
        let id = request.id;
        let result = handler(peer, &request, std::mem::take(&mut reader.files));
        if result.is_ok()
            && let Some(announced) = &announced
            && (announced.interface, announced.method) == (&*request.interface, request.method)
        {
            return tell(&stream, id, &announced.changes);
        }
        match write_message(&mut &stream, &Message::Response(Response { id, result })) {
            // Nothing was written, so the caller can still be told.
            Err(FrameError::TooLarge(_)) => {
                let result = Err(CallError::Failed("response too large".into()));
                write_message(&mut &stream, &Message::Response(Response { id, result }))?;
            }
            other => other?,
        }
    }
    Ok(())
}

/// Serves a subscription until the subscriber goes.
fn tell(stream: &UnixStream, id: u64, changes: &Changes) -> Result<(), FrameError> {
    let mut version = changes.version();
    loop {
        let body = encode_body(&version).map_err(|e| io::Error::other(e.to_string()))?;
        let response = Response {
            id,
            result: Ok(body),
        };
        write_message(&mut &*stream, &Message::Response(response))?;
        let told = version;
        while version == told {
            version = changes.after(told, LOOK);
            // A subscriber sends nothing more: anything from it, or its end, finishes this.
            if version == told && peek(stream) != Waiting::Nothing {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applications_are_held_to_less_than_the_system() {
        let limits = Limits {
            apps: Some(AppLimits {
                first_uid: 100,
                per_user: 2,
                total: 3,
            }),
            ..Limits::default()
        };
        let open = HashMap::from([(100, 2), (5, 2)]);
        assert!(!limits.admit(&open, 100));
        assert!(limits.admit(&open, 101));
        assert!(limits.admit(&open, 5));

        let open = HashMap::from([(100, 2), (101, 1)]);
        assert!(!limits.admit(&open, 102));
        assert!(limits.admit(&open, 5));
    }
}
