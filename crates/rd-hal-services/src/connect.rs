//! Keeping the wired interface configured, with what the network's DHCP server says.

use crate::dhcp::{self, Kind, Lease};
use nix::sys::socket::{setsockopt, sockopt};
use rd_hal_linux::netlink;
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

/// Configures the interface and returns how long that is good for.
fn connect(interface: &str, id: u32, current: &Current) -> io::Result<Duration> {
    let index: u32 = attribute(interface, "ifindex")?
        .parse()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    netlink::bring_up(index)?;
    let lease = obtain(interface, id)?;
    let mut held = current.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = held.as_ref().filter(|old| old.address != lease.address) {
        netlink::remove_address(index, old.address, old.prefix)?;
    }
    netlink::set_address(index, lease.address, lease.prefix)?;
    if let Some(gateway) = lease.gateway {
        netlink::set_gateway(index, gateway)?;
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
    // Renewed halfway through, and no more often than once a minute.
    let good = Duration::from_secs(u64::from(lease.seconds / 2).max(60));
    *held = Some(lease);
    Ok(good)
}

/// Connects in the background, and keeps the lease renewed. An interface that is missing or has
/// no server is tried again, and reported once.
pub fn keep_connected(interface: &'static str, current: Current) {
    thread::spawn(move || {
        let mut failing = false;
        for id in std::process::id()..=u32::MAX {
            let wait = match connect(interface, id, &current) {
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
            thread::sleep(wait);
        }
    });
}
