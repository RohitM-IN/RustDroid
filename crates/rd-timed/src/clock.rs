//! Keeping the device's clock right by a time server, while the user wants it to be.

use crate::sntp;
use nix::sys::time::TimeSpec;
use nix::time::{ClockId, clock_settime};
use rd_interfaces::config::{self, TIME_AUTOMATIC};
use rd_service::connect;
use std::io;
use std::net::{ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A public pool. A product would ask it for a name of its own before shipping.
const SERVER: &str = "pool.ntp.org:123";
/// How long a server has to answer.
const PATIENCE: Duration = Duration::from_secs(3);
/// Between looking at whether it is to ask.
const LOOK: Duration = Duration::from_secs(2);
/// Between attempts that failed, and between ones that worked.
const RETRY: Duration = Duration::from_secs(30);
const AGAIN: Duration = Duration::from_secs(12 * 60 * 60);
/// A clock no further out than this is left alone.
const CLOSE: Duration = Duration::from_secs(1);

/// The one named on the kernel's command line with `rd.ntp=`, as a test does.
fn server() -> String {
    let line = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let named = line
        .split_whitespace()
        .find_map(|w| w.strip_prefix("rd.ntp="));
    named.unwrap_or(SERVER).to_owned()
}

/// On unless switched off, which it is also taken to be when that cannot be asked.
fn wanted() -> bool {
    let set = connect(config::NAME)
        .and_then(|mut c| Ok(c.invoke::<config::Get>(&TIME_AUTOMATIC.into())?));
    set.is_ok_and(|value| value.as_deref() != Some("off"))
}

/// The time since 1970, as the server has it now.
fn ask(server: &str) -> io::Result<Duration> {
    let mut found = server.to_socket_addrs()?;
    let address = found.find(|a| a.is_ipv4()).ok_or(io::ErrorKind::NotFound)?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.connect(address)?;
    // Anything that the next question will not have.
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let mark = since.as_nanos() as u64 ^ u64::from(std::process::id()) << 32;
    let asked = Instant::now();
    socket.send(&sntp::request(mark))?;
    let mut packet = [0; 128];
    let length = socket.recv(&mut packet)?;
    let (sent, held) = sntp::answer(&packet[..length], mark).ok_or(io::ErrorKind::InvalidData)?;
    // Half of what the packets spent on the way went into bringing the answer back.
    Ok(sent + asked.elapsed().saturating_sub(held) / 2)
}

/// Asks, and puts the clock right if it is out. Says by how many seconds it was moved.
fn correct(server: &str) -> io::Result<i64> {
    let right = ask(server)?;
    let had = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    if right.abs_diff(had) <= CLOSE {
        return Ok(0);
    }
    clock_settime(ClockId::CLOCK_REALTIME, TimeSpec::from_duration(right))?;
    Ok(right.as_secs() as i64 - had.as_secs() as i64)
}

/// Runs for as long as the service does.
pub fn keep() {
    let server = server();
    // When to ask next; `None` while it is not wanted, so that switching it on asks at once.
    let mut due: Option<Instant> = None;
    let mut failing = false;
    loop {
        if !wanted() {
            due = None;
        } else if due.is_none_or(|due| Instant::now() >= due) {
            let wait = match correct(&server) {
                Ok(moved) => {
                    match moved {
                        0 => println!("[TIME] the clock agrees with the network"),
                        _ => println!("[TIME] clock set from the network, moved {moved} s"),
                    }
                    failing = false;
                    AGAIN
                }
                Err(error) => {
                    // Said once: a device may be offline for days.
                    if !std::mem::replace(&mut failing, true) {
                        println!("[TIME] no time from {server}: {error}");
                    }
                    RETRY
                }
            };
            due = Some(Instant::now() + wait);
        }
        std::thread::sleep(LOOK);
    }
}
