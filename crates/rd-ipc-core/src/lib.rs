//! RustDroid IPC wire protocol: message types and framing, independent of any transport.
//!
//! Every byte read from a peer is untrusted. See `docs/IPC.md` for the format.

mod error;
mod frame;
mod message;
mod method;

pub use error::{DecodeError, FrameError};
pub use frame::{HEADER_LEN, MAX_PAYLOAD_LEN, PROTOCOL_VERSION, read_message, write_message};
pub use message::{CallError, Message, Request, Response, decode_body, encode_body};
pub use method::{Method, check_interface, dispatch};
