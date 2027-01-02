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

/// Stops a server that sends a little at a time from going on for ever.
struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if Instant::now() > self.until {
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

fn said(error: io::Error) -> String {
    error.to_string()
}

fn connect(server: &str) -> Result<Timed, String> {
    let address = server
        .to_socket_addrs()
        .map_err(said)?
        .next()
        .ok_or("the server has no address")?;
    let stream = TcpStream::connect_timeout(&address, PATIENCE).map_err(said)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(said)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(said)?;
    Ok(Timed {
        stream,
        until: Instant::now() + WHOLE,
    })
}

/// Has the proxy join this connection to the server, for what goes on it to be between them.
fn tunnel(stream: &mut Timed, server: &str) -> Result<(), String> {
    let request = format!("CONNECT {server} HTTP/1.1\r\nHost: {server}\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(said)?;
    // A byte at a time, so as to take nothing of what follows.
    let (mut answer, mut byte) = (Vec::new(), [0]);
    while !answer.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).map_err(said)?;
        answer.push(byte[0]);
        if answer.len() > HEADERS {
            return Err("the proxy's answer is too long".into());
        }
    }
    let status = answer.split(|&b| b == b' ').nth(1).unwrap_or_default();
    if !status.starts_with(b"2") {
        let status = String::from_utf8_lossy(status);
        return Err(format!("the proxy answered {status}"));
    }
    Ok(())
}

/// What an answer says.
struct Answer {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
}

/// Reads an answer to its end. One that stops short is an error, over HTTPS too.
fn answer(stream: impl Read, limit: usize) -> Result<Answer, String> {
    let mut reply = Vec::new();
    let read = stream
        .take((limit + HEADERS) as u64 + 1)
        .read_to_end(&mut reply);
    // TLS says so if the other end did not say it was done, which only a length can make good.
    let unsaid = match read {
        Ok(_) => false,
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => true,
        Err(e) => return Err(said(e)),
    };
    let at = reply
        .windows(4)
        .position(|four| four == b"\r\n\r\n")
        .ok_or("the reply is cut short")?;
    let head = String::from_utf8_lossy(&reply[..at]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|line| line.split(' ').nth(1));
    let status = status
        .and_then(|s| s.parse().ok())
        .ok_or("the reply is not HTTP")?;
    let (mut location, mut length) = (None, None);
    for (name, value) in lines.filter_map(|line| line.split_once(':')) {
        let value = value.trim();
        if name.eq_ignore_ascii_case("location") {
            location = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("content-length") {
            let told: usize = value
                .parse()
                .map_err(|_| "the reply's length is no number")?;
            length = Some(told);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            // Not for an HTTP 1.0 request.
            return Err("the server sent the reply in pieces".into());
        }
    }
    let mut body = reply.split_off(at + 4);
    match length {
        Some(length) if length > limit => return Err("the reply is too large".into()),
        Some(length) if body.len() < length => return Err("the reply is cut short".into()),
        Some(length) => body.truncate(length),
        None if unsaid => return Err("the reply is cut short".into()),
        None if body.len() > limit => return Err("the reply is too large".into()),
        None => {}
    }
    Ok(Answer {
        status,
        location,
        body,
    })
}

fn ask(
    url: &Url,
    proxy: Option<&Proxy>,
    roots: &Arc<RootCertStore>,
    limit: usize,
) -> Result<Answer, String> {
    let server = url.server();
    let proxy = proxy.filter(|p| p.used_for(&url.host));
    let first = proxy.map_or_else(|| server.clone(), |p| format!("{}:{}", p.host, p.port));
    let mut stream = connect(&first)?;
    // A proxy that is not tunnelled through is asked for the whole address.
    let origin = match proxy {
        Some(_) if !url.secure => format!("http://{server}"),
        _ => String::new(),
    };
    let host = match url.port == if url.secure { 443 } else { 80 } {
        true => server.rsplit_once(':').map_or("", |(host, _)| host),
        false => server.as_str(),
    };
    // HTTP 1.0 has the server send the body whole and close.
    let request = format!(
        "GET {origin}{path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: RustDroid\r\n\r\n",
        path = url.path
    );
    if !url.secure {
        stream.write_all(request.as_bytes()).map_err(said)?;
        return answer(stream, limit);
    }
    if proxy.is_some() {
        tunnel(&mut stream, &server)?;
    }
    let provider = Arc::new(rustls_graviola::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(Arc::clone(roots))
        .with_no_client_auth();
    let name = ServerName::try_from(url.host.clone()).map_err(|e| e.to_string())?;
    let connection = ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let mut stream = StreamOwned::new(connection, stream);
    stream.write_all(request.as_bytes()).map_err(said)?;
    answer(stream, limit)
}

fn fetch(
    address: &str,
    proxy: Option<&Proxy>,
    roots: RootCertStore,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let roots = Arc::new(roots);
    let mut url = Url::parse(address)?;
    for _ in 0..=MOVES {
        let found = ask(&url, proxy, &roots, limit)?;
        match found.status {
            200 => return Ok(found.body),
            301 | 302 | 303 | 307 | 308 => {
                let to = found
                    .location
                    .ok_or("sent elsewhere, without saying where")?;
                url = url.moved(&to)?;
            }
            status => return Err(format!("the server answered {status}")),
        }
    }
    Err("sent elsewhere too many times".into())
}

/// Fetches what is at `address`, an `http` or `https` one, taking at most `limit` bytes of it.
/// `proxy` is the network's, if it has one. This waits for the server.
pub fn get(address: &str, proxy: Option<&Proxy>, limit: usize) -> Result<Vec<u8>, String> {
    let roots = webpki_roots::TLS_SERVER_ROOTS.iter().cloned();
    fetch(address, proxy, roots.collect(), limit)
}

#[cfg(test)]
mod tests;
