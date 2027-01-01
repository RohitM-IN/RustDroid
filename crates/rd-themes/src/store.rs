//! The store: files on a web server, listed in `index.toml`. Looks are data and checked as any
//! other file is; theme apps are signed packages that the package service checks, and that it
//! takes from here only if they hold no program. So plain HTTP is enough to fetch them.

use crate::catalogue::{File, MOST, Source};
use rd_ui::look::{self, LOOK_LIMIT};
use serde::Deserialize;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
/// Headers and all, for a file of text.
const REPLY_LIMIT: usize = LOOK_LIMIT + 4096;
/// The largest theme app taken.
const APP_LIMIT: usize = 16 << 20;

/// A theme app the store has: its package is `<id>.rdpkg`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Deserialize)]
struct Index {
    #[serde(default)]
    looks: Vec<String>,
    #[serde(default)]
    apps: Vec<App>,
    #[serde(default)]
    featured: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offer {
    /// Newest first.
    pub files: Vec<File>,
    pub apps: Vec<App>,
    /// Editor's choices, by id.
    pub featured: Vec<String>,
}

/// The body of a reply, if it says all is well.
fn body(mut reply: Vec<u8>) -> Result<Vec<u8>, String> {
    let at = reply
        .windows(4)
        .position(|four| four == b"\r\n\r\n")
        .ok_or("the reply is cut short")?;
    let status = reply[..at].split(|&b| b == b' ').nth(1).unwrap_or_default();
    if !status.starts_with(b"200") {
        let status = String::from_utf8_lossy(status);
        return Err(format!("the server answered {status}"));
    }
    Ok(reply.split_off(at + 4))
}

/// The proxy to reach `host:port` through, as `host:port`, if the network has one for it.
#[cfg(target_os = "linux")]
fn through(server: &str) -> Option<String> {
    use rd_interfaces::network::{ActiveProxy, NAME};
    let mut network = rd_service::connect(NAME).ok()?;
    let proxy = network.invoke::<ActiveProxy>(&()).ok()??;
    let host = server.rsplit_once(':').map_or(server, |(host, _)| host);
    proxy
        .used_for(host)
        .then(|| format!("{}:{}", proxy.host, proxy.port))
}

#[cfg(not(target_os = "linux"))]
fn through(_server: &str) -> Option<String> {
    None
}

/// Fetches `file` from `server`, which is `host:port`, taking at most `limit` bytes.
fn get(server: &str, file: &str, limit: usize) -> Result<Vec<u8>, String> {
    get_through(through(server), server, file, limit)
}

fn get_through(
    proxy: Option<String>,
    server: &str,
    file: &str,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let fail = |error: std::io::Error| error.to_string();
    let address = proxy
        .as_deref()
        .unwrap_or(server)
        .to_socket_addrs()
        .map_err(fail)?
        .next()
        .ok_or("the server has no address")?;
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE).map_err(fail)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(fail)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(fail)?;
    // HTTP 1.0 has the server send the body whole and close.
    // A proxy is asked for the whole address.
    let origin = proxy.map_or_else(String::new, |_| format!("http://{server}"));
    let request = format!("GET {origin}/{file} HTTP/1.0\r\nHost: {server}\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(fail)?;
    let mut reply = Vec::new();
    stream
        .take(limit as u64 + 1)
        .read_to_end(&mut reply)
        .map_err(fail)?;
    if reply.len() > limit {
        return Err("the reply is too large".into());
    }
    body(reply)
}

fn text(server: &str, file: &str) -> Result<String, String> {
    String::from_utf8(get(server, file, REPLY_LIMIT)?).map_err(|_| "it is not text".to_owned())
}

/// Everything the store offers. A file that breaks the rules is left out and said.
pub fn offer(server: &str) -> Result<Offer, String> {
    let index: Index =
        toml::from_str(&text(server, "index.toml")?).map_err(|e| e.message().to_owned())?;
    let mut files = Vec::new();
    for id in index.looks.iter().filter(|id| look::is_id(id)).take(MOST) {
        let read = text(server, &format!("{id}.{}", look::ENDING))
            .and_then(|text| look::parse(id, &text).map(|_| text));
        match read {
            Ok(text) => files.push(File {
                id: id.clone(),
                source: Source::Store,
                text,
            }),
            Err(why) => println!("[THEMES] left out {id}: {why}"),
        }
    }
    let apps = index
        .apps
        .into_iter()
        .filter(|app| rd_package::valid_id(&app.id))
        .take(MOST)
        .collect();
    Ok(Offer {
        files,
        apps,
        featured: index.featured,
    })
}

/// The package of a theme app.
pub fn package(server: &str, id: &str) -> Result<Vec<u8>, String> {
    get(server, &format!("{id}.rdpkg"), APP_LIMIT)
}

/// Keeps a file on this device.
pub fn save(folder: &Path, id: &str, text: &str) -> std::io::Result<()> {
    let path = folder.join(format!("{id}.{}", look::ENDING));
    rd_ui::icons::replace(&path, text.as_bytes())
}

pub fn remove(folder: &Path, id: &str) -> std::io::Result<()> {
    fs::remove_file(folder.join(format!("{id}.{}", look::ENDING)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const EMBER: &str = include_str!("../../../themes/store/ember.rdtheme");

    #[test]
    fn a_proxy_is_asked_for_the_whole_address() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy = listener.local_addr().unwrap().to_string();
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 256];
            let length = stream.read(&mut request).unwrap();
            stream.write_all(b"HTTP/1.0 200 OK\r\n\r\nyes").unwrap();
            String::from_utf8_lossy(&request[..length]).into_owned()
        });
        let got = get_through(Some(proxy), "store.test:8000", "index.toml", 100);
        assert_eq!(got.unwrap(), b"yes");
        let request = asked.join().unwrap();
        assert!(request.starts_with("GET http://store.test:8000/index.toml HTTP/1.0\r\n"));
    }

    #[test]
    fn what_a_server_lists_is_fetched_and_checked() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut asked = [0; 256];
                let length = stream.read(&mut asked).unwrap();
                let asked = String::from_utf8_lossy(&asked[..length]).into_owned();
                let file = asked.split_whitespace().nth(1).unwrap_or_default();
                let body = match file {
                    "/index.toml" => "looks = [\"ember\", \"broken\", \"missing\"]".to_owned(),
                    "/ember.rdtheme" => EMBER.to_owned(),
                    "/broken.rdtheme" => "name = 1".to_owned(),
                    _ => {
                        stream.write_all(b"HTTP/1.0 404 No\r\n\r\n").unwrap();
                        continue;
                    }
                };
                let reply = format!("HTTP/1.0 200 OK\r\n\r\n{body}");
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        let offer = offer(&server).unwrap();
        let found: Vec<&str> = offer.files.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(found, ["ember"]);
    }
}
