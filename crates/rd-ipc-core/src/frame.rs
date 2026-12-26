//! A message on the wire: its length, then its bytes.

use crate::{FrameError, Message, decode_body, encode_body};
use std::io::{self, Read, Write};

pub const PROTOCOL_VERSION: u16 = 1;
/// Version (`u16`) then payload length (`u32`), both little-endian.
pub const HEADER_LEN: usize = 6;
/// Bounds what a peer can make us allocate. Bulk data needs another mechanism.
pub const MAX_PAYLOAD_LEN: usize = 64 * 1024;

/// Writes one frame. Nothing is written if the message is too large.
pub fn write_message(writer: &mut impl Write, message: &Message) -> Result<(), FrameError> {
    let payload = encode_body(message).map_err(|e| FrameError::Decode(e.into()))?;
    if payload.len() > MAX_PAYLOAD_LEN {
        return Err(FrameError::TooLarge(payload.len()));
    }
    // One buffer, so that a frame is normally sent by one system call.
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&payload);
    writer.write_all(&frame)?;
    writer.flush()?;
    Ok(())
}

/// Reads one frame. Returns `None` if the peer closed the stream between frames.
pub fn read_message(reader: &mut impl Read) -> Result<Option<Message>, FrameError> {
    let mut header = [0; HEADER_LEN];
    let first = loop {
        match reader.read(&mut header) {
            Ok(0) => return Ok(None),
            Ok(n) => break n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    };
    reader.read_exact(&mut header[first..])?;

    let [v0, v1, l0, l1, l2, l3] = header;
    let version = u16::from_le_bytes([v0, v1]);
    if version != PROTOCOL_VERSION {
        return Err(FrameError::Version(version));
    }
    let len = u32::from_le_bytes([l0, l1, l2, l3]) as usize;
    if len > MAX_PAYLOAD_LEN {
        return Err(FrameError::TooLarge(len));
    }
    let mut payload = vec![0; len];
    reader.read_exact(&mut payload)?;
    Ok(Some(decode_body(&payload)?))
}
