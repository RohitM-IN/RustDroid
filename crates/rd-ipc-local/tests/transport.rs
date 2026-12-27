//! Calls over real sockets.

#![cfg(target_os = "linux")]

use rd_ipc_core::{CallError, MAX_PAYLOAD_LEN, Method, Request, encode_body};
use rd_ipc_local::{Changes, Client, ClientError, Limits, Peer, Server};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use std::{env, fs, process, thread};

const TIMEOUT: Duration = Duration::from_secs(5);
const ECHO: u16 = 0;
const WHOAMI: u16 = 1;
const HUGE: u16 = 2;
const SLOW: u16 = 3;

fn handle(peer: Peer, request: &Request) -> Result<Vec<u8>, CallError> {
    match request.method {
        ECHO => Ok(request.body.clone()),
        WHOAMI => Ok(peer.pid.to_le_bytes().to_vec()),
        HUGE => Ok(vec![0; MAX_PAYLOAD_LEN]),
        SLOW => {
            thread::sleep(Duration::from_millis(300));
            Ok(vec![])
        }
        _ => Err(CallError::UnknownMethod),
    }
}

fn socket_path(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("rd-{}-{name}.sock", process::id()));
    let _ = fs::remove_file(&path);
    path
}

fn start(name: &str, limits: Limits) -> PathBuf {
    let path = socket_path(name);
    let server = Server::bind(&path, 0o600, limits).unwrap();
    thread::spawn(move || server.serve(handle));
    path
}

fn call(client: &mut Client, method: u16, body: &[u8]) -> Result<Vec<u8>, ClientError> {
    client.call("test", 1, method, body.to_vec())
}

#[test]
fn one_connection_serves_many_calls_and_survives_call_errors() {
    let path = start("calls", Limits::default());
    let mut client = Client::connect(&path, TIMEOUT).unwrap();

    assert_eq!(call(&mut client, ECHO, b"one").unwrap(), b"one");
    assert!(matches!(
        call(&mut client, 99, b""),
        Err(ClientError::Call(CallError::UnknownMethod))
    ));
    assert!(matches!(
        call(&mut client, HUGE, b""),
        Err(ClientError::Call(CallError::Failed(_)))
    ));
    assert!(matches!(
        call(&mut client, ECHO, &vec![0; MAX_PAYLOAD_LEN]),
        Err(ClientError::Transport(_))
    ));
    assert_eq!(call(&mut client, ECHO, b"two").unwrap(), b"two");
}

/// Re-runs this test binary as the client, to cross a real process boundary.
#[test]
fn kernel_reports_the_calling_process() {
    const CHILD: &str = "RD_IPC_TEST_SOCKET";
    if let Some(path) = env::var_os(CHILD) {
        let mut client = Client::connect(path, TIMEOUT).unwrap();
        let pid = call(&mut client, WHOAMI, b"").unwrap();
        assert_eq!(pid, (process::id() as i32).to_le_bytes());
        return;
    }
    let path = start("creds", Limits::default());
    let status = Command::new(env::current_exe().unwrap())
        .args(["--exact", "kernel_reports_the_calling_process"])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn a_timed_out_client_cannot_read_the_late_reply() {
    let path = start("late", Limits::default());
    let mut client = Client::connect(&path, Duration::from_millis(50)).unwrap();
    assert!(matches!(
        call(&mut client, SLOW, b""),
        Err(ClientError::Transport(_))
    ));
    assert!(matches!(
        call(&mut client, ECHO, b""),
        Err(ClientError::Broken)
    ));
}

#[test]
fn garbage_and_stalled_peers_are_disconnected() {
    let limits = Limits {
        idle_timeout: Duration::from_millis(100),
        ..Limits::default()
    };
    let path = start("bad", limits);
    for bytes in [&b"not a frame"[..], &[1, 0, 10]] {
        let mut stream = UnixStream::connect(&path).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.write_all(bytes).unwrap();
        // End of stream, or a reset if unread bytes remained.
        match stream.read(&mut [0; 1]) {
            Ok(0) => {}
            Err(e) if e.kind() == ErrorKind::ConnectionReset => {}
            other => panic!("connection still open: {other:?}"),
        }
    }
    let mut client = Client::connect(&path, TIMEOUT).unwrap();
    assert_eq!(call(&mut client, ECHO, b"ok").unwrap(), b"ok");
}

#[test]
fn connections_are_capped_and_slots_are_returned() {
    let limits = Limits {
        connections: 1,
        ..Limits::default()
    };
    let path = start("cap", limits);
    let mut first = Client::connect(&path, TIMEOUT).unwrap();
    call(&mut first, ECHO, b"").unwrap();

    let mut second = Client::connect(&path, TIMEOUT).unwrap();
    assert!(call(&mut second, ECHO, b"").is_err());

    drop(first);
    let admitted = (0..100).any(|_| {
        thread::sleep(Duration::from_millis(10));
        let mut client = Client::connect(&path, TIMEOUT).unwrap();
        call(&mut client, ECHO, b"").is_ok()
    });
    assert!(admitted);
}

#[test]
fn bind_replaces_only_dead_sockets() {
    let kind = |path: &PathBuf| {
        Server::bind(path, 0o600, Limits::default())
            .err()
            .map(|e| e.kind())
    };

    let live = start("live", Limits::default());
    assert_eq!(kind(&live), Some(ErrorKind::AddrInUse));

    let file = socket_path("file");
    fs::write(&file, b"keep").unwrap();
    assert_eq!(kind(&file), Some(ErrorKind::AlreadyExists));
    assert_eq!(fs::read(&file).unwrap(), b"keep");

    let stale = socket_path("stale");
    drop(Server::bind(&stale, 0o600, Limits::default()).unwrap());
    // Another test starting a process holds a copy of every descriptor until the program is
    // loaded, so the closed socket can answer for a moment longer.
    let free = (0..100).any(|_| {
        let free = kind(&stale).is_none();
        if !free {
            thread::sleep(Duration::from_millis(10));
        }
        free
    });
    assert!(free, "a dead socket was not replaced");
}

#[test]
fn one_user_cannot_exceed_its_share() {
    let limits = Limits {
        per_user: 1,
        ..Limits::default()
    };
    let path = start("share", limits);
    let mut first = Client::connect(&path, TIMEOUT).unwrap();
    call(&mut first, ECHO, b"").unwrap();
    let mut second = Client::connect(&path, TIMEOUT).unwrap();
    assert!(call(&mut second, ECHO, b"").is_err());
}

/// The client runs as a separate process: the pixels cross a real process boundary.
#[test]
fn a_shared_buffer_reaches_another_process() {
    use rd_buffer::Buffer;
    use rd_ipc_core::Method;
    use std::os::fd::AsFd;

    struct Sum;
    impl Method for Sum {
        const INTERFACE: &'static str = "test";
        const VERSION: u16 = 1;
        const ID: u16 = 0;
        type Args = ();
        type Reply = u64;
    }

    const CHILD: &str = "RD_IPC_TEST_BUFFER_SOCKET";
    if let Some(path) = env::var_os(CHILD) {
        let mut client = Client::connect(path, TIMEOUT).unwrap();
        let buffer = Buffer::new(4, 2).unwrap();
        buffer.write(&[1; 32]).unwrap();
        let sum = client.invoke_with_files::<Sum>(&(), &[buffer.as_fd()]);
        assert_eq!(sum.unwrap(), 32);
        let files = vec![buffer.as_fd(); rd_ipc_local::MAX_FILES + 1];
        assert!(client.invoke_with_files::<Sum>(&(), &files).is_err());
        return;
    }
    let path = socket_path("buffer");
    let server = Server::bind(&path, 0o600, Limits::default()).unwrap();
    thread::spawn(move || {
        server.serve_with_files(|_, request, mut files| {
            rd_ipc_core::dispatch::<Sum>(request, |()| {
                let file = files.pop().ok_or(CallError::InvalidArguments)?;
                let buffer =
                    Buffer::from_fd(file, 4, 2).map_err(|_| CallError::InvalidArguments)?;
                let pixels = buffer.read().map_err(|_| CallError::InvalidArguments)?;
                Ok(pixels.iter().map(|&b| u64::from(b)).sum())
            })
        })
    });
    let status = Command::new(env::current_exe().unwrap())
        .args(["--exact", "a_shared_buffer_reaches_another_process"])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert!(status.success());
}

struct Watch;

impl Method for Watch {
    const INTERFACE: &'static str = "test";
    const VERSION: u16 = 1;
    const ID: u16 = 9;
    type Args = ();
    type Reply = u64;
}

#[test]
fn subscribers_are_told_of_changes_and_refused_ones_are_not() {
    let changes = Changes::new(1);
    let serve = |name: &str, allow: bool| {
        let path = socket_path(name);
        let server = Server::bind(&path, 0o600, Limits::default()).unwrap();
        let server = server.announce::<Watch>(changes.clone());
        thread::spawn(move || {
            server.serve(move |_, _| match allow {
                true => Ok(encode_body(&0u64).unwrap()),
                false => Err(CallError::PermissionDenied),
            })
        });
        Client::connect(&path, TIMEOUT).unwrap()
    };

    let mut subscription = serve("watch", true).subscribe::<Watch>().unwrap();
    assert_eq!(subscription.version(), 1);
    assert!(!subscription.changed().unwrap());

    changes.set(5);
    assert_eq!(subscription.wait().unwrap(), 5);
    // Changes missed in between are not queued for: the latest is what matters.
    changes.changed();
    changes.changed();
    while subscription.version() != 7 {
        subscription.wait().unwrap();
    }

    let refused = serve("refused", false).subscribe::<Watch>();
    assert!(matches!(
        refused,
        Err(ClientError::Call(CallError::PermissionDenied))
    ));
}
