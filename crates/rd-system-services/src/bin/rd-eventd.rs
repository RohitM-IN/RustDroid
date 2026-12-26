//! System event bus.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::events::{NAME, Publish, Since};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::{Events, require_system};
    use std::sync::Mutex;

    let events = Mutex::new(Events::default());
    let own_uid = nix::unistd::getuid().as_raw();

    rd_service::publish(NAME, move |peer, request| {
        let mut events = events
            .lock()
            .map_err(|_| CallError::Failed("poisoned".into()))?;
        match request.method {
            Publish::ID => dispatch::<Publish>(request, |(topic, payload)| {
                require_system(peer.uid, own_uid)?;
                events.publish(topic, payload, peer.uid)
            }),
            _ => dispatch::<Since>(request, |(topic, after)| Ok(events.since(&topic, after))),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
