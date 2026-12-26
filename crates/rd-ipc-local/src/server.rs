use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
use rd_ipc_core::{CallError, FrameError, Message, Request, Response};
use rd_ipc_core::{read_message, write_message};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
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
    /// A connection that stalls this long, reading or writing, is closed.
    pub idle_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 64,
            idle_timeout: Duration::from_secs(30),
        }
    }
}

pub struct Server {
    listener: UnixListener,
    limits: Limits,
}

impl Server {
    /// Listens on `path`, replacing a socket left behind by a dead server.
    /// `mode` sets who may connect: connecting needs write permission.
    pub fn bind(path: impl AsRef<Path>, mode: u32, limits: Limits) -> io::Result<Self> {
        let path = path.as_ref();
        remove_stale_socket(path)?;
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
        Ok(Self { listener, limits })
    }

    /// Serves forever, with one thread per connection.
    pub fn serve<H>(self, handler: H) -> !
    where
        H: Fn(Peer, &Request) -> Result<Vec<u8>, CallError> + Send + Sync + 'static,
    {
        let handler = Arc::new(handler);
        let active = Arc::new(AtomicUsize::new(0));
        loop {
            let stream = match self.listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) => {
                    eprintln!("[IPC] accept failed: {error}");
                    // Running out of descriptors would otherwise spin.
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            // Only this thread increments, so the check cannot be raced past.
            if active.load(Ordering::Acquire) >= self.limits.connections {
                continue;
            }
            let slot = Slot::take(&active);
            let handler = Arc::clone(&handler);
            let timeout = self.limits.idle_timeout;
            let spawned = thread::Builder::new().spawn(move || {
                let _slot = slot;
                if let Err(error) = serve_connection(stream, timeout, handler.as_ref()) {
                    eprintln!("[IPC] connection closed: {error}");
                }
            });
            if let Err(error) = spawned {
                eprintln!("[IPC] cannot start a connection thread: {error}");
            }
        }
    }
}

/// One counted connection, released on drop.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(active: &Arc<AtomicUsize>) -> Self {
        active.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(active))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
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
    mut stream: UnixStream,
    timeout: Duration,
    handler: &H,
) -> Result<(), FrameError>
where
    H: Fn(Peer, &Request) -> Result<Vec<u8>, CallError>,
{
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let credentials = getsockopt(&stream, PeerCredentials).map_err(io::Error::from)?;
    let peer = Peer {
        pid: credentials.pid(),
        uid: credentials.uid(),
        gid: credentials.gid(),
    };

    while let Some(message) = read_message(&mut stream)? {
        let Message::Request(request) = message else {
            return Err(io::Error::new(ErrorKind::InvalidData, "peer sent a response").into());
        };
        let id = request.id;
        let result = handler(peer, &request);
        match write_message(&mut stream, &Message::Response(Response { id, result })) {
            // Nothing was written, so the caller can still be told.
            Err(FrameError::TooLarge(_)) => {
                let result = Err(CallError::Failed("response too large".into()));
                write_message(&mut stream, &Message::Response(Response { id, result }))?;
            }
            other => other?,
        }
    }
    Ok(())
}
