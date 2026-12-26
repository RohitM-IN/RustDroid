//! Typed methods, so that a call's arguments and reply are checked by the compiler.

use crate::{CallError, Request, decode_body, encode_body};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// One method of a versioned interface, with its argument and return types.
pub trait Method {
    const INTERFACE: &'static str;
    const VERSION: u16;
    const ID: u16;
    type Args: Serialize + DeserializeOwned;
    type Reply: Serialize + DeserializeOwned;
}

/// Server side: checks interface and version, so that handlers only match on `request.method`.
pub fn check_interface<M: Method>(request: &Request) -> Result<(), CallError> {
    if request.interface != M::INTERFACE {
        Err(CallError::UnknownInterface)
    } else if request.version != M::VERSION {
        Err(CallError::UnsupportedVersion)
    } else {
        Ok(())
    }
}

/// Server side: decodes the arguments of `M`, runs `run` and encodes its result.
pub fn dispatch<M: Method>(
    request: &Request,
    run: impl FnOnce(M::Args) -> Result<M::Reply, CallError>,
) -> Result<Vec<u8>, CallError> {
    check_interface::<M>(request)?;
    if request.method != M::ID {
        return Err(CallError::UnknownMethod);
    }
    let args = decode_body(&request.body).map_err(|_| CallError::InvalidArguments)?;
    encode_body(&run(args)?).map_err(|e| CallError::Failed(e.to_string()))
}
