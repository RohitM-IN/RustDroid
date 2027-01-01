//! Keeping an interface configured, with what the user set or the network's DHCP server says.

use crate::dhcp::{self, Kind, Lease};
use nix::sys::socket::{setsockopt, sockopt};
use rd_hal_linux::netlink;
use rd_interfaces::network::Manual;
use std::fs::{self, Permissions};
use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long a server has to answer.
const PATIENCE: Duration = Duration::from_secs(3);
/// A message unanswered this long is sent again: one sent before the link is ready is lost.
const RESEND: Duration = Duration::from_millis(500);
/// Between attempts that failed.
const RETRY: Duration = Duration::from_secs(5);
/// How often to look whether another network was joined, or it was set up otherwise.
const LOOK: Duration = Duration::from_secs(1);
/// How often what was set by hand is applied again.
const AGAIN: Duration = Duration::from_secs(60);

/// Where programs look up which servers translate names: `/etc/resolv.conf` points here.
const RESOLVER: &str = "/run/rd/resolv.conf";

/// Replaces the list of name servers in one step, so that it is never read half written.
fn write_resolver(servers: &[Ipv4Addr]) -> io::Result<()> {
    let text: String = servers
        .iter()
        .map(|server| format!("nameserver {server}\n"))
        .collect();
    let new = format!("{RESOLVER}.new");
    fs::write(&new, text)?;
    fs::set_permissions(&new, Permissions::from_mode(0o644))?;
    fs::rename(new, RESOLVER)
}

/// The address an interface has now, for the service to report.
pub type Current = Arc<Mutex<Option<Lease>>>;

fn attribute(interface: &str, name: &str) -> io::Result<String> {
    let value = fs::read_to_string(format!("/sys/class/net/{interface}/{name}"))?;
    Ok(value.trim().to_owned())
}

fn hardware_address(interface: &str) -> io::Result<[u8; 6]> {
    let text = attribute(interface, "address")?;
    let mut mac = [0; 6];
    let mut parts = text.split(':');
    for byte in &mut mac {
        let part = parts.next().and_then(|p| u8::from_str_radix(p, 16).ok());
        *byte = part.ok_or(io::ErrorKind::InvalidData)?;
    }
    Ok(mac)
}

/// Sends `message` to everyone, and waits for an answer to it.
fn exchange(
    socket: &UdpSocket,
    message: &[u8],
    id: u32,
    mac: [u8; 6],
) -> io::Result<(Kind, Lease)> {
    let deadline = Instant::now() + PATIENCE;
    let mut packet = [0; 1500];
    while Instant::now() < deadline {
        socket.send_to(message, (Ipv4Addr::BROADCAST, 67))?;
        let resend = Instant::now() + RESEND;
        while Instant::now() < resend {
            let length = match socket.recv(&mut packet) {
                Ok(length) => length,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            };
            if let Some(answer) = dhcp::parse(&packet[..length], id, mac) {
                return Ok(answer);
            }
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn obtain(interface: &str, id: u32) -> io::Result<Lease> {
    let mac = hardware_address(interface)?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 68))?;
    // Sends from this interface, which has no address or route yet.
    setsockopt(&socket, sockopt::BindToDevice, &interface.into())?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(RESEND))?;
    let (kind, offer) = exchange(&socket, &dhcp::discover(id, mac), id, mac)?;
    if kind != Kind::Offer {
        return Err(io::Error::other("no address was offered"));
    }
    match exchange(&socket, &dhcp::request(id, mac, &offer), id, mac)? {
        (Kind::Ack, lease) => Ok(lease),
        _ => Err(io::Error::other("the address was refused")),
    }
}

/// The network an interface is on, by its Wi-Fi name if it has one, and what was set for it by
/// hand. `None` while it is on no network.
pub type Wanted = Option<(Option<String>, Option<Manual>)>;

fn index(interface: &str) -> io::Result<u32> {
    let index = attribute(interface, "ifindex")?.parse();
    Ok(index.map_err(|_| io::ErrorKind::InvalidData)?)
}

/// Takes the address away, and with it the routes through it.
fn release(interface: &str, current: &Current) {
    let mut held = current.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(old) = held.take() else {
        return;
    };
    let removed =
        index(interface).and_then(|index| netlink::remove_address(index, old.address, old.prefix));
    if let Err(error) = removed {
        println!("[NETD] {interface}: cannot remove {}: {error}", old.address);
    }
    let _ = write_resolver(&[]);
}

/// Configures the interface and returns how long that is good for.
fn connect(
    interface: &str,
    id: u32,
    manual: Option<&Manual>,
    current: &Current,
) -> io::Result<Duration> {
    let number = index(interface)?;
    netlink::bring_up(number)?;
    let lease = match manual {
        Some(set) => Lease {
            address: set.address,
            prefix: set.prefix,
            gateway: set.gateway,
            dns: set.dns.clone(),
            server: Ipv4Addr::UNSPECIFIED,
            seconds: 0,
        },
        None => obtain(interface, id)?,
    };
    let mut held = current.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = held.as_ref().filter(|old| old.address != lease.address) {
        netlink::remove_address(number, old.address, old.prefix)?;
    }
    netlink::set_address(number, lease.address, lease.prefix)?;
    if let Some(gateway) = lease.gateway {
        netlink::set_gateway(number, gateway)?;
    }
    if held.as_ref() != Some(&lease) {
        let gateway = lease.gateway.map_or("none".into(), |g| g.to_string());
        println!(
            "[NETD] {interface}: {}/{} gateway {gateway} dns {:?}",
            lease.address, lease.prefix, lease.dns
        );
    }
    // Every time, as the file does not outlive whatever cleared the runtime directory.
    if let Err(error) = write_resolver(&lease.dns) {
        println!("[NETD] cannot write {RESOLVER}: {error}");
    }
    // A lease is renewed halfway through, and no more often than once a minute.
    let good = match manual {
        Some(_) => AGAIN,
        None => Duration::from_secs(u64::from(lease.seconds / 2)).max(AGAIN),
    };
    *held = Some(lease);
    Ok(good)
}

/// Connects in the background, keeps the lease renewed, and starts over when `wanted` changes.
/// An interface that is missing or has no server is tried again, and reported once.
pub fn keep_connected(
    interface: &'static str,
    current: Current,
    wanted: impl Fn() -> io::Result<Wanted> + Send + 'static,
) {
    thread::spawn(move || {
        let mut failing = false;
        let mut applied: Wanted = None;
        let mut due = Instant::now();
        let mut id = std::process::id();
        loop {
            // If it cannot be told, what there is stays.
            if let Ok(now) = wanted()
                && now != applied
            {
                release(interface, &current);
                (applied, due, failing) = (now, Instant::now(), false);
            }
            if let Some((_, manual)) = applied.as_ref().filter(|_| Instant::now() >= due) {
                id = id.wrapping_add(1);
                let wait = match connect(interface, id, manual.as_ref(), &current) {
                    Ok(good) => {
                        failing = false;
                        good
                    }
                    Err(error) => {
                        if !std::mem::replace(&mut failing, true) {
                            println!("[NETD] {interface}: cannot connect: {error}");
                        }
                        RETRY
                    }
                };
                due = Instant::now() + wait;
            }
            thread::sleep(LOOK);
        }
    });
}
