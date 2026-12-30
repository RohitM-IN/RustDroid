//! The DHCP messages needed to ask a network for an address (RFC 2131). No I/O, so that it can
//! be tested.

use std::net::Ipv4Addr;

const MAGIC: [u8; 4] = [99, 130, 83, 99];
/// Where the options begin.
const OPTIONS: usize = 240;

const SUBNET_MASK: u8 = 1;
const ROUTER: u8 = 3;
const DNS: u8 = 6;
const REQUESTED_ADDRESS: u8 = 50;
const LEASE_TIME: u8 = 51;
const MESSAGE_TYPE: u8 = 53;
const SERVER: u8 = 54;
const WANTED: u8 = 55;
const END: u8 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Offer,
    Ack,
    Nak,
}

/// What a server offers or grants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub address: Ipv4Addr,
    /// Bits of the address that name the network.
    pub prefix: u8,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Vec<Ipv4Addr>,
    pub server: Ipv4Addr,
    pub seconds: u32,
}

fn message(id: u32, mac: [u8; 6], options: &[(u8, &[u8])]) -> Vec<u8> {
    let mut packet = vec![0; OPTIONS];
    // A request, over Ethernet, with six-byte addresses.
    packet[..3].copy_from_slice(&[1, 1, 6]);
    packet[4..8].copy_from_slice(&id.to_be_bytes());
    // Answer by broadcast, as there is no address to answer to yet.
    packet[10] = 0x80;
    packet[28..34].copy_from_slice(&mac);
    packet[236..OPTIONS].copy_from_slice(&MAGIC);
    for &(code, value) in options {
        packet.extend([code, value.len() as u8]);
        packet.extend_from_slice(value);
    }
    packet.push(END);
    packet
}

/// Asks who will give an address.
pub fn discover(id: u32, mac: [u8; 6]) -> Vec<u8> {
    let wanted = [SUBNET_MASK, ROUTER, DNS];
    message(id, mac, &[(MESSAGE_TYPE, &[1]), (WANTED, &wanted)])
}

/// Takes up an offer.
pub fn request(id: u32, mac: [u8; 6], offer: &Lease) -> Vec<u8> {
    let wanted = [SUBNET_MASK, ROUTER, DNS];
    message(
        id,
        mac,
        &[
            (MESSAGE_TYPE, &[3]),
            (REQUESTED_ADDRESS, &offer.address.octets()),
            (SERVER, &offer.server.octets()),
            (WANTED, &wanted),
        ],
    )
}

fn address(bytes: &[u8]) -> Option<Ipv4Addr> {
    Some(Ipv4Addr::from(<[u8; 4]>::try_from(bytes.get(..4)?).ok()?))
}

/// Reads a server's answer to the message numbered `id`. `None` for anything else, including
/// what is cut short.
pub fn parse(packet: &[u8], id: u32, mac: [u8; 6]) -> Option<(Kind, Lease)> {
    let answer = packet.len() > OPTIONS
        && packet[0] == 2
        && packet[4..8] == id.to_be_bytes()
        && packet[28..34] == mac
        && packet[236..OPTIONS] == MAGIC;
    if !answer {
        return None;
    }
    let mut lease = Lease {
        address: address(&packet[16..])?,
        prefix: 24,
        gateway: None,
        dns: Vec::new(),
        server: Ipv4Addr::UNSPECIFIED,
        seconds: 3600,
    };
    let mut kind = None;
    let mut rest = &packet[OPTIONS..];
    while let [code, after @ ..] = rest {
        match *code {
            END => break,
            // Padding.
            0 => rest = after,
            code => {
                let (&length, after) = after.split_first()?;
                let value = after.get(..usize::from(length))?;
                rest = &after[usize::from(length)..];
                match code {
                    MESSAGE_TYPE => {
                        kind = match value.first()? {
                            2 => Some(Kind::Offer),
                            5 => Some(Kind::Ack),
                            6 => Some(Kind::Nak),
                            _ => None,
                        }
                    }
                    SUBNET_MASK => {
                        lease.prefix = u32::from(address(value)?).leading_ones() as u8;
                    }
                    ROUTER => lease.gateway = address(value),
                    DNS => {
                        lease.dns = value
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .filter_map(|at| address(at))
                            .collect()
                    }
                    SERVER => lease.server = address(value)?,
                    LEASE_TIME => {
                        lease.seconds = u32::from_be_bytes(value.try_into().ok()?);
                    }
                    _ => {}
                }
            }
        }
    }
    Some((kind?, lease))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: [u8; 6] = [2, 0, 0, 0, 0, 1];

    fn answer(options: &[(u8, &[u8])]) -> Vec<u8> {
        let mut packet = message(7, MAC, options);
        packet[0] = 2;
        packet[16..20].copy_from_slice(&[10, 0, 2, 15]);
        packet
    }

    #[test]
    fn an_offer_is_read() {
        let packet = answer(&[
            (MESSAGE_TYPE, &[2]),
            (SUBNET_MASK, &[255, 255, 255, 0]),
            (ROUTER, &[10, 0, 2, 2]),
            (DNS, &[10, 0, 2, 3, 1, 1, 1, 1]),
            (SERVER, &[10, 0, 2, 2]),
            (LEASE_TIME, &86_400u32.to_be_bytes()),
        ]);
        let (kind, lease) = parse(&packet, 7, MAC).unwrap();
        assert_eq!(kind, Kind::Offer);
        assert_eq!(lease.address, Ipv4Addr::new(10, 0, 2, 15));
        assert_eq!((lease.prefix, lease.seconds), (24, 86_400));
        assert_eq!(lease.gateway, Some(Ipv4Addr::new(10, 0, 2, 2)));
        assert_eq!(lease.dns.len(), 2);
    }

    #[test]
    fn what_is_not_the_answer_is_refused() {
        let packet = answer(&[(MESSAGE_TYPE, &[5])]);
        assert!(parse(&packet, 8, MAC).is_none());
        assert!(parse(&packet, 7, [0; 6]).is_none());
        assert!(parse(&discover(7, MAC), 7, MAC).is_none());
        // Every way of cutting it short is survived.
        for length in 0..packet.len() {
            let _ = parse(&packet[..length], 7, MAC);
        }
        let mut long = answer(&[]);
        long.truncate(OPTIONS);
        long.extend([MESSAGE_TYPE, 200, 5]);
        assert!(parse(&long, 7, MAC).is_none());
    }
}
