//! The store: files on a web server, listed in `index.toml`. Looks are data and checked as any
//! other file is; theme apps are signed packages that the package service checks, and that it
//! takes from here only if they hold no program.
//!
//! The store is reached by HTTPS unless its address says `http://`, over which someone on the
//! network could change what is offered.

use crate::catalogue::{File, MOST, Source};
use rd_interfaces::network::Proxy;
use rd_ui::look::{self, LOOK_LIMIT};
use serde::Deserialize;
use std::fs;
use std::path::Path;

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

/// The network's proxy, if it has one.
#[cfg(target_os = "linux")]
fn proxy() -> Option<Proxy> {
    use rd_interfaces::network::{ActiveProxy, NAME};
    let mut network = rd_service::connect(NAME).ok()?;
    network.invoke::<ActiveProxy>(&()).ok()?
}

#[cfg(not(target_os = "linux"))]
fn proxy() -> Option<Proxy> {
    None
}

/// Where `file` is in the store at `server`: `host:port` or an address starting `https://` or
/// `http://`, either of them with a folder after it if need be.
fn address(server: &str, file: &str) -> String {
    let server = server.trim_end_matches('/');
    match server.contains("://") {
        true => format!("{server}/{file}"),
        false => format!("https://{server}/{file}"),
    }
}

/// Fetches `file` from the store, taking at most `limit` bytes of it.
fn get(server: &str, file: &str, limit: usize) -> Result<Vec<u8>, String> {
    rd_http::get(&address(server, file), proxy().as_ref(), limit)
}

fn text(server: &str, file: &str) -> Result<String, String> {
    String::from_utf8(get(server, file, LOOK_LIMIT)?).map_err(|_| "it is not text".to_owned())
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
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const EMBER: &str = include_str!("../../../themes/store/ember.rdtheme");

    #[test]
    fn a_store_without_a_scheme_is_reached_by_https() {
        let at = |server| address(server, "index.toml");
        assert_eq!(at("store.test"), "https://store.test/index.toml");
        assert_eq!(
            at("store.test:8000/looks/"),
            "https://store.test:8000/looks/index.toml"
        );
        assert_eq!(
            at("http://10.0.2.2:8088"),
            "http://10.0.2.2:8088/index.toml"
        );
    }

    #[test]
    fn what_a_server_lists_is_fetched_and_checked() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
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
