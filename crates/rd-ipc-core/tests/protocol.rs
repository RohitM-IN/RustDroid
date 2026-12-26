//! The wire format: what is accepted and what is refused.

use rd_ipc_core::*;
use std::io::{self, Read};

fn request(body: Vec<u8>) -> Message {
    Message::Request(Request {
        id: 1,
        interface: "a".into(),
        version: 2,
        method: 3,
        body,
    })
}

fn frame(message: &Message) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_message(&mut bytes, message).unwrap();
    bytes
}

fn raw_frame(version: u16, len: u32, payload: &[u8]) -> Vec<u8> {
    [&version.to_le_bytes()[..], &len.to_le_bytes()[..], payload].concat()
}

fn read(mut bytes: &[u8]) -> Result<Option<Message>, FrameError> {
    read_message(&mut bytes)
}

/// Delivers one byte per call, as a slow socket may.
struct Trickle<'a>(&'a [u8]);

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.len().min(1).min(buf.len());
        buf[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

#[test]
fn consecutive_messages_round_trip_over_partial_reads() {
    let messages = [
        request(vec![9; 300]),
        Message::Response(Response {
            id: 1,
            result: Ok(vec![4]),
        }),
        Message::Response(Response {
            id: 2,
            result: Err(CallError::Failed("no".into())),
        }),
    ];
    let bytes: Vec<u8> = messages.iter().flat_map(frame).collect();
    let mut reader = Trickle(&bytes);
    for message in messages {
        assert_eq!(read_message(&mut reader).unwrap(), Some(message));
    }
    assert_eq!(read_message(&mut reader).unwrap(), None);
}

/// Fails if the encoding changes, which requires a new `PROTOCOL_VERSION`.
#[test]
fn wire_format_is_stable() {
    assert_eq!(
        frame(&request(vec![7])),
        [1, 0, 8, 0, 0, 0, 0, 1, 1, b'a', 2, 3, 1, 7]
    );
}

#[test]
fn truncation_at_any_point_is_an_error() {
    let bytes = frame(&request(vec![7; 10]));
    for len in 1..bytes.len() {
        assert!(
            matches!(read(&bytes[..len]), Err(FrameError::Io(e)) if e.kind() == io::ErrorKind::UnexpectedEof),
            "length {len}"
        );
    }
}

#[test]
fn bad_headers_are_rejected_without_reading_a_payload() {
    assert!(matches!(
        read(&raw_frame(2, 0, &[])),
        Err(FrameError::Version(2))
    ));
    assert!(matches!(
        read(&raw_frame(1, u32::MAX, &[])),
        Err(FrameError::TooLarge(_))
    ));
}

#[test]
fn bad_payloads_are_rejected() {
    // Unknown message variant.
    assert!(matches!(
        read(&raw_frame(1, 1, &[99])),
        Err(FrameError::Decode(DecodeError::Malformed(_)))
    ));
    let mut payload = frame(&request(vec![]))[HEADER_LEN..].to_vec();
    payload.push(0);
    assert!(matches!(
        read(&raw_frame(1, payload.len() as u32, &payload)),
        Err(FrameError::Decode(DecodeError::TrailingBytes))
    ));
}

#[test]
fn oversized_messages_are_not_written() {
    let mut out = Vec::new();
    let result = write_message(&mut out, &request(vec![0; MAX_PAYLOAD_LEN]));
    assert!(matches!(result, Err(FrameError::TooLarge(_))));
    assert!(out.is_empty());
}

#[test]
fn arbitrary_payloads_never_panic() {
    // A small xorshift generator keeps the test repeatable.
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..20_000 {
        let len = (next() % 64) as usize;
        let payload: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        let _ = read(&raw_frame(PROTOCOL_VERSION, len as u32, &payload));
    }
}

#[test]
fn bodies_are_typed() {
    let body = encode_body(&("wifi", 5u32)).unwrap();
    assert_eq!(decode_body::<(String, u32)>(&body), Ok(("wifi".into(), 5)));
    assert!(decode_body::<(String, u32)>(&body[..2]).is_err());
}
