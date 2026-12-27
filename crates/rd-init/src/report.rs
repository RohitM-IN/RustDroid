//! Tells the log service what has crashed, from a thread of its own: init must never wait for it.

use rd_interfaces::log::{Crashed, Exit, NAME};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

/// Crashes waiting to be told. Further ones are dropped.
const QUEUE: usize = 64;
/// Once a second, long enough for a log service that is itself being restarted.
const ATTEMPTS: u32 = 60;

pub fn start() -> SyncSender<Exit> {
    let (crashes, waiting) = sync_channel::<Exit>(QUEUE);
    thread::spawn(move || {
        for crash in waiting {
            for _ in 0..ATTEMPTS {
                let told = rd_service::connect(NAME)
                    .is_ok_and(|mut log| log.invoke::<Crashed>(&crash).is_ok());
                if told {
                    break;
                }
                thread::sleep(Duration::from_secs(1));
            }
        }
    });
    crashes
}
