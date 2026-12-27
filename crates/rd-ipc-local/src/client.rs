//! Connecting to a service and calling it.

use crate::files::Sender;
use crate::peek::{Waiting, peek};
use rd_ipc_core::{CallError, FrameError, Message, Method, Request};
use rd_ipc_core::{decode_body, encode_body, read_message, write_message};
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;
use std::{error, fmt, io};

#[derive(Debug)]
pub enum ClientError {
    /// The server carried out no call and said why.
    Call(CallError),
    Transport(FrameError),
    /// The server closed the connection or sent something other than the awaited response.
    Protocol,
    /// An earlier failure left the connection unusable. Connect again.
    Broken,
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Call(error) => write!(f, "call failed: {error:?}"),
            Self::Transport(error) => error.fmt(f),
            Self::Protocol => f.write_str("the server broke the protocol or disconnected"),
            Self::Broken => f.write_str("connection is no longer usable"),
        }
    }
}

impl error::Error for ClientError {}

/// A blocking connection that makes one call at a time.
pub struct Client {
    stream: UnixStream,
    next_id: u64,
    broken: bool,
}

impl Client {
    /// `timeout` bounds each read and write, so it limits how long a server may take to answer.
    pub fn connect(path: impl AsRef<Path>, timeout: Duration) -> io::Result<Self> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(Self {
            stream,
            next_id: 0,
            broken: false,
        })
    }

    /// Calls a typed method.
    pub fn invoke<M: Method>(&mut self, args: &M::Args) -> Result<M::Reply, ClientError> {
        self.invoke_with_files::<M>(args, &[])
    }

    /// Calls a typed method, sending up to [`MAX_FILES`](crate::MAX_FILES) open files with it.
    pub fn invoke_with_files<M: Method>(
        &mut self,
        args: &M::Args,
        files: &[BorrowedFd<'_>],
    ) -> Result<M::Reply, ClientError> {
        let body =
            encode_body(args).map_err(|e| ClientError::Transport(FrameError::Decode(e.into())))?;
        let reply = self.send(M::INTERFACE, M::VERSION, M::ID, body, files)?;
        decode_body(&reply).map_err(|e| ClientError::Transport(e.into()))
    }

    pub fn call(
        &mut self,
        interface: &str,
        version: u16,
        method: u16,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, ClientError> {
        self.send(interface, version, method, body, &[])
    }

    fn send(
        &mut self,
        interface: &str,
        version: u16,
        method: u16,
        body: Vec<u8>,
        files: &[BorrowedFd<'_>],
    ) -> Result<Vec<u8>, ClientError> {
        if self.broken {
            return Err(ClientError::Broken);
        }
        self.next_id += 1;
        let id = self.next_id;
        let request = Message::Request(Request {
            id,
            interface: interface.into(),
            version,
            method,
            body,
        });
        let mut sender = Sender {
            stream: &self.stream,
            files,
        };
        match write_message(&mut sender, &request) {
            Ok(()) => {}
            // Rejected before anything was sent.
            Err(error @ FrameError::TooLarge(_)) => return Err(ClientError::Transport(error)),
            Err(error) => return Err(self.fail(ClientError::Transport(error))),
        }
        match read_message(&mut self.stream) {
            Ok(Some(Message::Response(response))) if response.id == id => {
                response.result.map_err(ClientError::Call)
            }
            Ok(_) => Err(self.fail(ClientError::Protocol)),
            // A late reply must not be taken as the answer to the next call.
            Err(error) => Err(self.fail(ClientError::Transport(error))),
        }
    }

    /// Turns the connection into a subscription, through a method the server announces.
    pub fn subscribe<M: Method<Args = (), Reply = u64>>(
        mut self,
    ) -> Result<Subscription, ClientError> {
        let version = self.invoke::<M>(&())?;
        Ok(Subscription {
            client: self,
            version,
        })
    }

    fn fail(&mut self, error: ClientError) -> ClientError {
        self.broken = true;
        error
    }
}

/// A connection on which a service says when something has changed.
pub struct Subscription {
    client: Client,
    version: u64,
}

impl Subscription {
    /// The version last told of.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Takes in whatever has been sent, without waiting. `true` if the version differs now.
    pub fn changed(&mut self) -> Result<bool, ClientError> {
        let before = self.version;
        loop {
            match peek(&self.client.stream) {
                Waiting::Nothing => return Ok(self.version != before),
                Waiting::Data => self.read()?,
                Waiting::Closed => return Err(ClientError::Protocol),
            }
        }
    }

    /// Waits, however long, for the version to differ.
    pub fn wait(&mut self) -> Result<u64, ClientError> {
        let before = self.version;
        self.client
            .stream
            .set_read_timeout(None)
            .map_err(|e| ClientError::Transport(FrameError::Io(e)))?;
        while self.version == before {
            self.read()?;
        }
        Ok(self.version)
    }

    fn read(&mut self) -> Result<(), ClientError> {
        match read_message(&mut self.client.stream) {
            Ok(Some(Message::Response(response))) if response.id == self.client.next_id => {
                let body = response.result.map_err(ClientError::Call)?;
                self.version = decode_body(&body).map_err(|e| ClientError::Transport(e.into()))?;
                Ok(())
            }
            Ok(_) => Err(ClientError::Protocol),
            Err(error) => Err(ClientError::Transport(error)),
        }
    }
}
