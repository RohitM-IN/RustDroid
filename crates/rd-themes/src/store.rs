//! The store: theme files on a web server, listed in `index.toml`. Nothing from it is run, and
//! everything it sends is checked as a theme file is, so plain HTTP is enough to fetch it.

use crate::catalogue::{self, Entry, FILE_LIMIT, MOST, Source};
use serde::Deserialize;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
/// Headers and all.
const REPLY_LIMIT: usize = 4 * FILE_LIMIT;

#[derive(Deserialize)]
struct Index {
    themes: Vec<String>,
    #[serde(default)]
    featured: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offer {
    pub themes: Vec<Entry>,
    /// Editor's choices, by id.
    pub featured: Vec<String>,
}

/// The body of a reply, if it says all is well.
fn body(reply: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(reply).map_err(|_| "the reply is not text")?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("the reply is cut short")?;
    let status = head.split_whitespace().nth(1).unwrap_or_default();
    if status != "200" {
        return Err(format!("the server answered {status}"));
    }
    Ok(body.to_owned())
}

/// Fetches `file` from `server`, which is `host:port`.
fn get(server: &str, file: &str) -> Result<String, String> {
    let fail = |error: std::io::Error| error.to_string();
    let address = server
        .to_socket_addrs()
        .map_err(fail)?
        .next()
        .ok_or("the server has no address")?;
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE).map_err(fail)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(fail)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(fail)?;
    // HTTP 1.0 has the server send the body whole and close.
    let request = format!("GET /{file} HTTP/1.0\r\nHost: {server}\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(fail)?;
    let mut reply = Vec::new();
    stream
        .take(REPLY_LIMIT as u64 + 1)
        .read_to_end(&mut reply)
        .map_err(fail)?;
    if reply.len() > REPLY_LIMIT {
        return Err("the reply is too large".into());
    }
    body(&reply)
}

/// Everything the store offers. A theme that breaks the rules is left out and said.
pub fn offer(server: &str) -> Result<Offer, String> {
    let index: Index =
        toml::from_str(&get(server, "index.toml")?).map_err(|e| e.message().to_owned())?;
    let mut themes = Vec::new();
    for id in index
        .themes
        .iter()
        .filter(|id| catalogue::is_id(id))
        .take(MOST)
    {
        let read = get(server, &format!("{id}.toml"))
            .and_then(|text| catalogue::parse(id, &text, Source::Store));
        match read {
            Ok(entry) => themes.push(entry),
            Err(why) => println!("[THEMES] left out {id}: {why}"),
        }
    }
    Ok(Offer {
        themes,
        featured: index.featured,
    })
}

/// Keeps a theme on this device.
pub fn save(folder: &Path, entry: &Entry) -> std::io::Result<()> {
    let part = folder.join(format!("{}.part", entry.id));
    fs::write(&part, &entry.text)?;
    fs::rename(part, folder.join(format!("{}.toml", entry.id)))
}

pub fn remove(folder: &Path, id: &str) -> std::io::Result<()> {
    fs::remove_file(folder.join(format!("{id}.toml")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const EMBER: &str = include_str!("../../../themes/store/ember.toml");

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
                    "/index.toml" => "themes = [\"ember\", \"broken\", \"missing\"]".to_owned(),
                    "/ember.toml" => EMBER.to_owned(),
                    "/broken.toml" => "name = 1".to_owned(),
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
        let found: Vec<&str> = offer.themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(found, ["ember"]);
    }
}
