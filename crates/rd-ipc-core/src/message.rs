//! The requests and replies that are exchanged.

use crate::DecodeError;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// One frame's content. Variant order is part of the wire format: only append.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    Request(Request),
    Response(Response),
}

/// A call to one method of a versioned interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Chosen by the caller and echoed in the response.
    pub id: u64,
    /// Interface name, for example `rustdroid.network`.
    pub interface: String,
    /// Version of the interface the caller was built against.
    pub version: u16,
    pub method: u16,
    /// Method arguments, encoded with [`encode_body`].
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    /// The encoded return value, or why the call was not carried out.
    pub result: Result<Vec<u8>, CallError>,
}

/// Failures every interface can report. Variant order is part of the wire format: only append.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallError {
    UnknownInterface,
    UnsupportedVersion,
    UnknownMethod,
    InvalidArguments,
    PermissionDenied,
    Failed(String),
}

/// Encodes method arguments or a return value.
pub fn encode_body<T: Serialize>(value: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_allocvec(value)
}

/// Decodes a value that must use up all of `bytes`.
pub fn decode_body<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    match postcard::take_from_bytes(bytes)? {
        (value, []) => Ok(value),
        _ => Err(DecodeError::TrailingBytes),
    }
}
