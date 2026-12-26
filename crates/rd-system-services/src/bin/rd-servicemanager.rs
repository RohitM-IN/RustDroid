//! Maps service names to sockets.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::manager::{List, Lookup, Register, SOCKET};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::{Registry, may_register, require_system};
    use std::os::unix::net::UnixStream;
    use std::sync::Mutex;
    use std::time::Duration;

    // `--exit-after-secs N` exercises recovery in the boot test.
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, secs] = args.as_slice()
        && flag == "--exit-after-secs"
        && let Ok(secs) = secs.parse()
    {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            println!("[MANAGER] Exiting intentionally for testing");
            std::process::exit(1);
        });
    }

    let server = rd_service::bind(SOCKET)?;
    let dir = rd_service::runtime_dir();
    let alive = move |socket: &str| UnixStream::connect(dir.join(socket)).is_ok();
    let own_uid = nix::unistd::getuid().as_raw();
    let registry = Mutex::new(Registry::default());

    println!("[MANAGER] Service manager listening");
    server.serve(move |peer, request| {
        let mut registry = registry
            .lock()
            .map_err(|_| CallError::Failed("poisoned".into()))?;
        match request.method {
            Register::ID => dispatch::<Register>(request, |entry| {
                may_register(&entry, peer.uid, own_uid)?;
                registry.register(entry, &alive)
            }),
            Lookup::ID => dispatch::<Lookup>(request, |name| Ok(registry.lookup(&name, &alive))),
            _ => dispatch::<List>(request, |()| {
                require_system(peer.uid, own_uid)?;
                Ok(registry.list(&alive))
            }),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
