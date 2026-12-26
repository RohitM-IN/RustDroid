//! System event bus.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_interfaces::events::{NAME, OPEN_TOPIC, Publish, Since, Wait};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_service::is_system;
    use rd_system_services::{Events, require_system};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let events = Mutex::new(Events::default());
    // Signalled on every publication.
    let published = Condvar::new();
    let own_uid = nix::unistd::getuid().as_raw();

    // Applications may only learn that they are to open.
    let may_read = move |uid, topic: &str| {
        if is_system(uid) || topic == OPEN_TOPIC {
            Ok(())
        } else {
            Err(CallError::PermissionDenied)
        }
    };

    rd_service::publish_to_apps(NAME, move |peer, request, _| {
        let mut events = events
            .lock()
            .map_err(|_| CallError::Failed("poisoned".into()))?;
        match request.method {
            Publish::ID => dispatch::<Publish>(request, |(topic, payload)| {
                require_system(peer.uid, own_uid)?;
                let sequence = events.publish(topic, payload, peer.uid)?;
                published.notify_all();
                Ok(sequence)
            }),
            Wait::ID => dispatch::<Wait>(request, |(topic, after)| {
                may_read(peer.uid, &topic)?;
                // Shorter than the client's timeout. Releases the lock while waiting.
                let (events, _) = published
                    .wait_timeout_while(events, Duration::from_secs(1), |e| {
                        e.since(&topic, after).is_empty()
                    })
                    .map_err(|_| CallError::Failed("poisoned".into()))?;
                Ok(events.since(&topic, after))
            }),
            _ => dispatch::<Since>(request, |(topic, after)| {
                may_read(peer.uid, &topic)?;
                Ok(events.since(&topic, after))
            }),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
