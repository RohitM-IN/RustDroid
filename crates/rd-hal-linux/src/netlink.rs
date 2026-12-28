//! Configuring a network interface through the kernel's routing socket. Needs `CAP_NET_ADMIN`.

use rustix::net::netlink::SocketAddrNetlink;
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketType, recv, sendto, socket};
use std::io;
use std::net::Ipv4Addr;

const NEW_LINK: u16 = 16;
const NEW_ADDRESS: u16 = 20;
const DELETE_ADDRESS: u16 = 21;
const NEW_ROUTE: u16 = 24;
const ERROR: u16 = 2;
/// A request that wants to be told how it went.
const REQUEST: u16 = 0x1 | 0x4;
/// Make it, or replace what is there.
const REPLACE: u16 = 0x100 | 0x400;
const UP: u32 = 1;
const IPV4: u8 = 2;

/// An attribute: its length and kind, then the value padded to four bytes.
fn attribute(body: &mut Vec<u8>, kind: u16, value: &[u8]) {
    body.extend((4 + value.len() as u16).to_ne_bytes());
    body.extend(kind.to_ne_bytes());
    body.extend_from_slice(value);
    body.resize(body.len().next_multiple_of(4), 0);
}

fn send(kind: u16, flags: u16, body: &[u8]) -> io::Result<()> {
    let socket = socket(AddressFamily::NETLINK, SocketType::RAW, None)?;
    let mut message = Vec::new();
    message.extend((16 + body.len() as u32).to_ne_bytes());
    message.extend(kind.to_ne_bytes());
    message.extend((REQUEST | flags).to_ne_bytes());
    // Sequence and port: one message at a time, from a socket of its own.
    message.extend([0; 8]);
    message.extend_from_slice(body);
    let kernel = SocketAddrNetlink::new(0, 0);
    sendto(&socket, &message, SendFlags::empty(), &kernel)?;
    let mut reply = [0; 1024];
    let (length, _) = recv(&socket, &mut reply, RecvFlags::empty())?;
    let reply = &reply[..length.min(reply.len())];
    // An acknowledgement is an error message with the error zero.
    match (reply.get(4..6), reply.get(16..20)) {
        (Some(kind), Some(code)) if kind == ERROR.to_ne_bytes() => {
            match i32::from_ne_bytes([code[0], code[1], code[2], code[3]]) {
                0 => Ok(()),
                code => Err(io::Error::from_raw_os_error(-code)),
            }
        }
        _ => Err(io::Error::other("the kernel did not answer")),
    }
}

/// Turns the interface numbered `index` on.
pub fn bring_up(index: u32) -> io::Result<()> {
    let mut body = vec![0; 4];
    body.extend(index.to_ne_bytes());
    body.extend(UP.to_ne_bytes());
    body.extend(UP.to_ne_bytes());
    send(NEW_LINK, 0, &body)
}

fn address_body(index: u32, address: Ipv4Addr, prefix: u8) -> Vec<u8> {
    let mut body = vec![IPV4, prefix, 0, 0];
    body.extend(index.to_ne_bytes());
    // The address at this end, and the broadcast address of its network.
    attribute(&mut body, 2, &address.octets());
    attribute(&mut body, 1, &address.octets());
    let host = u32::MAX.checked_shr(u32::from(prefix)).unwrap_or(0);
    attribute(&mut body, 4, &(u32::from(address) | host).to_be_bytes());
    body
}

pub fn set_address(index: u32, address: Ipv4Addr, prefix: u8) -> io::Result<()> {
    send(NEW_ADDRESS, REPLACE, &address_body(index, address, prefix))
}

pub fn remove_address(index: u32, address: Ipv4Addr, prefix: u8) -> io::Result<()> {
    send(DELETE_ADDRESS, 0, &address_body(index, address, prefix))
}

/// Sends what is for no known network to `gateway`.
pub fn set_gateway(index: u32, gateway: Ipv4Addr) -> io::Result<()> {
    // The main table, set at boot, everywhere, to one destination.
    let mut body = vec![IPV4, 0, 0, 0, 254, 3, 0, 1, 0, 0, 0, 0];
    attribute(&mut body, 5, &gateway.octets());
    attribute(&mut body, 4, &index.to_ne_bytes());
    send(NEW_ROUTE, REPLACE, &body)
}
