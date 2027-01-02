//! Fetching from the web.

use crate::Proxy;

/// Fetches what is at `address`, an `http` or `https` one, through the network's proxy if it has
/// one, taking at most `limit` bytes. Needs `internet = true` in the manifest.
///
/// This waits for the server, so call it on a thread of your own:
///
/// ```no_run
/// std::thread::spawn(|| match rd_sdk::fetch("https://example.org/", 64 * 1024) {
///     Ok(body) => println!("{} bytes", body.len()),
///     Err(why) => println!("could not fetch: {why}"),
/// });
/// ```
///
/// An HTTPS server has to have a certificate for its name that leads to an authority Mozilla
/// trusts, and the device's clock has to be right. Anything but the whole of what was asked for
/// is an error, said in words.
pub fn fetch(address: &str, limit: usize) -> Result<Vec<u8>, String> {
    rd_http::get(address, proxy().as_ref(), limit)
}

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
