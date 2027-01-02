//! Fetching from a web server, by HTTP or HTTPS. One request, answered whole.
//!
//! A server is trusted over HTTPS if its certificate is for the name asked and leads to an
//! authority Mozilla trusts. That takes the device's clock being right.

use rd_interfaces::network::Proxy;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a server has for each step, and for the whole of its answer.
const PATIENCE: Duration = Duration::from_secs(10);
const WHOLE: Duration = Duration::from_secs(120);
/// How large the headers of an answer may be.
const HEADERS: usize = 16 * 1024;
/// How many times it is sent elsewhere before it is given up on.
const MOVES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Url {
    secure: bool,
    /// A name or an address, without the brackets of an IPv6 one.
    host: String,
    port: u16,
    /// From the first `/`.
    path: String,
}

impl Url {
    fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("not a web address: {text}");
        // Anything else would let an address say more in the request than where to go.
        if !text.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(bad());
        }
        let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
        let secure = match scheme {
            "https" => true,
            "http" => false,
            _ => return Err(bad()),
        };
        let rest = rest.split('#').next().unwrap_or_default();
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        let (server, path) = rest.split_at(end);
        let path = match path.starts_with('/') {
            true => path.to_owned(),
            false => format!("/{path}"),
        };
        // A name and password before the host are not taken.
        if server.contains('@') {
            return Err(bad());
        }
        let (host, port) = match server.strip_prefix('[') {
            Some(v6) => {
                let (host, after) = v6.split_once(']').ok_or_else(bad)?;
                match after {
                    "" => (host, None),
                    _ => (host, Some(after.strip_prefix(':').ok_or_else(bad)?)),
                }
            }
            None => server
                .split_once(':')
                .map_or((server, None), |(host, port)| (host, Some(port))),
        };
        let usual = if secure { 443 } else { 80 };
        let port = port.map_or(Ok(usual), str::parse).map_err(|_| bad())?;
        if host.is_empty() || port == 0 {
            return Err(bad());
        }
        Ok(Self {
            secure,
            host: host.to_owned(),
            port,
            path,
        })
    }

    /// The host and port as written in a request.
    fn server(&self) -> String {
        match self.host.contains(':') {
            true => format!("[{}]:{}", self.host, self.port),
            false => format!("{}:{}", self.host, self.port),
        }
    }

    /// Where a `Location` header points, from here. Nowhere less safe than here.
    fn moved(&self, to: &str) -> Result<Self, String> {
        let next = if to.contains("://") {
            Self::parse(to)?
        } else if to.starts_with('/') && !to.starts_with("//") {
            Self {
                path: to.to_owned(),
                ..self.clone()
            }
        } else {
            return Err(format!("sent to {to}, which is not followed"));
        };
        if self.secure && !next.secure {
            return Err("sent from HTTPS to HTTP, which is not followed".into());
        }
        Ok(next)
    }
}

/// A connection, given up on after `until` if there is one, so that a server that sends a little
/// at a time cannot go on for ever.
struct Timed {
    stream: TcpStream,
    until: Option<Instant>,
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.until.is_some_and(|until| Instant::now() > until) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.read(buffer)
    }
}

impl Write for Timed {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// Why nothing could be fetched, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Asking again would get the same answer.
    Refused(String),
    /// It may work later: the server or the way to it failed.
    Broken(String),
}

impl Failure {
    pub fn why(&self) -> &str {
        match self {
            Self::Refused(why) | Self::Broken(why) => why,
        }
    }
}

fn broken(error: impl ToString) -> Failure {
    Failure::Broken(error.to_string())
}

fn refused(why: impl ToString) -> Failure {
    Failure::Refused(why.to_string())
}

fn connect(server: &str, whole: Option<Duration>) -> Result<Timed, Failure> {
    let address = server.to_socket_addrs().map_err(broken)?.next();
    let address = address.ok_or_else(|| broken("the server has no address"))?;
    let stream = TcpStream::connect_timeout(&address, PATIENCE).map_err(broken)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(broken)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(broken)?;
    Ok(Timed {
        stream,
        until: whole.map(|whole| Instant::now() + whole),
    })
}

/// Has the proxy join the connection to `server`, so that what goes on it is between them.
fn tunnel(stream: &mut Timed, server: &str) -> Result<(), Failure> {
    let request = format!("CONNECT {server} HTTP/1.1\r\nHost: {server}\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(broken)?;
    // A byte at a time, so as to take nothing of what follows.
    let (mut answer, mut byte) = (Vec::new(), [0]);
    while !answer.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).map_err(broken)?;
        answer.push(byte[0]);
        if answer.len() > HEADERS {
            return Err(broken("the proxy's answer is too long"));
        }
    }
    let status = answer.split(|&b| b == b' ').nth(1).unwrap_or_default();
    if !status.starts_with(b"2") {
        let status = String::from_utf8_lossy(status);
        return Err(broken(format!("the proxy answered {status}")));
    }
    Ok(())
}

/// The headers of an answer.
#[derive(Default)]
struct Head {
    status: u16,
    location: Option<String>,
    length: Option<u64>,
    /// `Content-Range`, as where it starts and how long the whole is.
    range: Option<(u64, u64)>,
    etag: Option<String>,
    modified: Option<String>,
}

impl Head {
    fn parse(text: &str) -> Result<Self, Failure> {
        let mut lines = text.split("\r\n");
        let status = lines.next().and_then(|line| line.split(' ').nth(1));
        let mut head = Self {
            status: status
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| refused("the reply is not HTTP"))?,
            ..Self::default()
        };
        for (name, value) in lines.filter_map(|line| line.split_once(':')) {
            let value = value.trim();
            if name.eq_ignore_ascii_case("location") {
                head.location = Some(value.to_owned());
            } else if name.eq_ignore_ascii_case("content-length") {
                let told = value.parse();
                head.length = Some(told.map_err(|_| refused("the reply's length is no number"))?);
            } else if name.eq_ignore_ascii_case("content-range") {
                head.range = content_range(value);
            } else if name.eq_ignore_ascii_case("etag") {
                // A weak one does not say the bytes are the same.
                head.etag = (!value.starts_with("W/")).then(|| value.to_owned());
            } else if name.eq_ignore_ascii_case("last-modified") {
                head.modified = Some(value.to_owned());
            } else if name.eq_ignore_ascii_case("transfer-encoding") {
                // Not for an HTTP 1.0 request.
                return Err(refused("the server sent the reply in pieces"));
            }
        }
        Ok(head)
    }
}

/// `bytes 10-99/100` as 10 and 100.
fn content_range(value: &str) -> Option<(u64, u64)> {
    let (span, whole) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (first, _) = span.split_once('-')?;
    Some((first.parse().ok()?, whole.parse().ok()?))
}

type Stream = Box<dyn Read + Send>;

/// Reads the headers, and leaves the stream at the start of the body.
fn head(mut stream: Stream) -> Result<(Head, Stream), Failure> {
    let (mut reply, mut some) = (Vec::new(), [0; 4096]);
    let at = loop {
        if let Some(at) = reply.windows(4).position(|four| four == b"\r\n\r\n") {
            break at;
        }
        if reply.len() > HEADERS {
            return Err(refused("the reply's headers are too long"));
        }
        match stream.read(&mut some) {
            Ok(0) => return Err(broken("the reply is cut short")),
            Ok(length) => reply.extend_from_slice(&some[..length]),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(broken("the reply is cut short"));
            }
            Err(e) => return Err(broken(e)),
        }
    };
    let head = Head::parse(&String::from_utf8_lossy(&reply[..at]))?;
    let rest = io::Cursor::new(reply.split_off(at + 4));
    Ok((head, Box::new(rest.chain(stream))))
}

/// One request and the headers of its answer. `after` asks for what follows so many bytes, if
/// it is still what the validator names.
fn ask(
    url: &Url,
    proxy: Option<&Proxy>,
    roots: &Arc<RootCertStore>,
    after: Option<(u64, &str)>,
    whole: Option<Duration>,
) -> Result<(Head, Stream), Failure> {
    let server = url.server();
    let proxy = proxy.filter(|p| p.used_for(&url.host));
    let first = proxy.map_or_else(|| server.clone(), |p| format!("{}:{}", p.host, p.port));
    let mut stream = connect(&first, whole)?;
    // A proxy that is not tunnelled through is asked for the whole address.
    let origin = match proxy {
        Some(_) if !url.secure => format!("http://{server}"),
        _ => String::new(),
    };
    let host = match url.port == if url.secure { 443 } else { 80 } {
        true => server.rsplit_once(':').map_or("", |(host, _)| host),
        false => server.as_str(),
    };
    let rest = after.map_or_else(String::new, |(from, validator)| {
        format!("Range: bytes={from}-\r\nIf-Range: {validator}\r\n")
    });
    // HTTP 1.0 has the server send the body whole and close.
    let request = format!(
        "GET {origin}{path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: RustDroid\r\n{rest}\r\n",
        path = url.path
    );
    if !url.secure {
        stream.write_all(request.as_bytes()).map_err(broken)?;
        return head(Box::new(stream));
    }
    if proxy.is_some() {
        tunnel(&mut stream, &server)?;
    }
    let provider = Arc::new(rustls_graviola::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(refused)?
        .with_root_certificates(Arc::clone(roots))
        .with_no_client_auth();
    let name = ServerName::try_from(url.host.clone()).map_err(refused)?;
    let connection = ClientConnection::new(Arc::new(config), name).map_err(refused)?;
    let mut stream = StreamOwned::new(connection, stream);
    stream.write_all(request.as_bytes()).map_err(broken)?;
    head(Box::new(stream))
}

/// The body of an answer. Reading one that stops short is an error, over HTTPS too.
pub struct Body {
    stream: Stream,
    /// How much is still to come, if the server said.
    left: Option<u64>,
}

impl Read for Body {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let most = self.left.map_or(buffer.len(), |left| {
            buffer
                .len()
                .min(usize::try_from(left).unwrap_or(usize::MAX))
        });
        if most == 0 {
            return Ok(0);
        }
        // Without a length, TLS says when the other end did not say it was done.
        let read = self.stream.read(&mut buffer[..most])?;
        if let Some(left) = &mut self.left {
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            *left -= read as u64;
        }
        Ok(read)
    }
}

/// An answer that has what was asked for, and its body still to be read.
pub struct Reply {
    /// Where in the whole the body starts: 0 unless the rest was asked for and given.
    pub from: u64,
    /// How long the whole is, if the server said.
    pub size: Option<u64>,
    /// Names this version, for asking for the rest of it later.
    pub validator: Option<String>,
    pub body: Body,
}

fn request(
    address: &str,
    proxy: Option<&Proxy>,
    roots: &Arc<RootCertStore>,
    after: Option<(u64, &str)>,
    whole: Option<Duration>,
) -> Result<Reply, Failure> {
    let mut url = Url::parse(address).map_err(refused)?;
    for _ in 0..=MOVES {
        let (head, stream) = ask(&url, proxy, roots, after, whole)?;
        let (from, size) = match (head.status, after) {
            (200, _) => (0, head.length),
            (206, Some((asked, _))) => match head.range {
                Some((from, size)) if from == asked => (from, Some(size)),
                _ => return Err(refused("the server sent another part than asked for")),
            },
            // What there was of it is longer than it is now: ask for all of it.
            (416, Some(_)) => return request(address, proxy, roots, None, whole),
            (301 | 302 | 303 | 307 | 308, _) => {
                let to = head.location;
                let to = to.ok_or_else(|| refused("sent elsewhere, without saying where"))?;
                url = url.moved(&to).map_err(refused)?;
                continue;
            }
            (status, _) => {
                let why = format!("the server answered {status}");
                return Err(match status {
                    408 | 429 | 500..=599 => broken(why),
                    _ => refused(why),
                });
            }
        };
        return Ok(Reply {
            from,
            size,
            validator: head.etag.or(head.modified),
            body: Body {
                stream,
                left: head.length,
            },
        });
    }
    Err(refused("sent elsewhere too many times"))
}

fn trusted() -> RootCertStore {
    webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect()
}

/// Starts fetching something of any size, to be read as it arrives. `after` asks for the rest of
/// what was begun before: how much there is of it, and the validator that came with it.
pub fn open(
    address: &str,
    proxy: Option<&Proxy>,
    after: Option<(u64, &str)>,
) -> Result<Reply, Failure> {
    request(address, proxy, &Arc::new(trusted()), after, None)
}

fn fetch(
    address: &str,
    proxy: Option<&Proxy>,
    roots: RootCertStore,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let reply = request(address, proxy, &Arc::new(roots), None, Some(WHOLE));
    let reply = reply.map_err(|e| e.why().to_owned())?;
    if reply.size.is_some_and(|size| size > limit as u64) {
        return Err("the reply is too large".into());
    }
    let mut body = Vec::new();
    let read = reply.body.take(limit as u64 + 1).read_to_end(&mut body);
    match read {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Err("the reply is cut short".into()),
        Err(e) => Err(e.to_string()),
        Ok(_) if body.len() > limit => Err("the reply is too large".into()),
        Ok(_) => Ok(body),
    }
}

/// Fetches what is at `address`, an `http` or `https` one, taking at most `limit` bytes of it.
/// `proxy` is the network's, if it has one. This waits for the server.
pub fn get(address: &str, proxy: Option<&Proxy>, limit: usize) -> Result<Vec<u8>, String> {
    fetch(address, proxy, trusted(), limit)
}

#[cfg(test)]
mod tests;
