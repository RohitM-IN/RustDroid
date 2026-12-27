//! Watches in one thread, and answers from what it last found.

use crate::index::Index;
use rd_interfaces::ids;
use rd_interfaces::index::{Entry, List, NAME, Page, Watch};
use rd_ipc_core::{CallError, dispatch};
use rd_service::Changes;
use std::io;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

/// Where each shared folder is, and what applications call it.
const PLACES: [(&str, &str); 2] = [("/data/shared", "/shared"), ("/sdcard", "/sdcard")];
/// Changes come in bursts, which are taken together.
const SETTLE: Duration = Duration::from_millis(100);
/// Bytes of entries in one reply, well within a message.
const PAGE: usize = 48 * 1024;

type Found = Arc<RwLock<(u64, Vec<Entry>)>>;

pub fn run() -> io::Result<()> {
    let mut index = Index::new(&PLACES)?;
    let found: Found = Arc::new(RwLock::new((index.version(), index.entries())));
    println!("[INDEX] {} entries", index.entries().len());

    let shown = Arc::clone(&found);
    let changes = Changes::new(index.version());
    let told = changes.clone();
    thread::spawn(move || {
        loop {
            match index.wait() {
                Ok(false) => {}
                Ok(true) => {
                    let latest = (index.version(), index.entries());
                    println!("[INDEX] changed: {} entries", latest.1.len());
                    let version = latest.0;
                    *shown.write().unwrap_or_else(|e| e.into_inner()) = latest;
                    // Told once the new entries are there to be read.
                    told.set(version);
                }
                Err(error) => println!("[INDEX] cannot watch: {error}"),
            }
            thread::sleep(SETTLE);
        }
    });

    rd_service::publish_watched::<Watch, _>(NAME, changes, move |peer, request, _| {
        if !rd_service::is_system(peer.uid) && !shares(peer.pid) {
            return Err(CallError::PermissionDenied);
        }
        let found = found.read().unwrap_or_else(|e| e.into_inner());
        match request.method {
            0 => dispatch::<Watch>(request, |()| Ok(found.0)),
            _ => dispatch::<List>(request, |from| Ok(page(found.0, &found.1, from))),
        }
    })
}

/// Whether the caller may read the shared folders itself.
fn shares(pid: i32) -> bool {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let groups = status.lines().find_map(|line| line.strip_prefix("Groups:"));
    let wanted = ids::SHARED_FILES.to_string();
    groups.is_some_and(|groups| groups.split_whitespace().any(|group| group == wanted))
}

fn page(version: u64, entries: &[Entry], from: u32) -> Page {
    let start = entries.len().min(from as usize);
    let mut bytes = 0;
    let count = entries[start..]
        .iter()
        .take_while(|entry| {
            bytes += entry.path.len() + 32;
            bytes <= PAGE
        })
        .count();
    let end = start + count;
    Page {
        version,
        entries: entries[start..end].to_vec(),
        next: (end < entries.len()).then_some(end as u32),
    }
}
