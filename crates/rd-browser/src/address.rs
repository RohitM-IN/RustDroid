//! Where typed text leads, and the names of addresses.

use url::Url;

/// The pages that come with the browser.
pub const LOCAL_PAGES: &str = "file:///opt/browser/pages/";
const SEARCH_ENGINE: &str = "https://duckduckgo.com/";

fn local(name: &str) -> Url {
    Url::parse(&format!("{LOCAL_PAGES}{name}.html")).expect("a fixed address")
}

/// The page a new tab is on.
pub fn home() -> Url {
    local("home")
}

/// Whether an address is that of the start page, which the browser draws itself.
pub fn is_home(url: &str) -> bool {
    url.strip_prefix(LOCAL_PAGES) == Some("home.html")
}

/// Whether an address is on the web.
pub fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Where what was typed leads: a page that comes with the browser, a site, or a search.
pub fn resolve(typed: &str) -> Url {
    let typed = typed.trim();
    if typed.is_empty() || typed.eq_ignore_ascii_case("home") {
        return home();
    }
    if typed.eq_ignore_ascii_case("demo") {
        return local("demo");
    }
    let site = if is_web(typed) {
        Url::parse(typed).ok()
    } else if typed.contains('.') && !typed.contains(' ') {
        Url::parse(&format!("https://{typed}")).ok()
    } else {
        None
    };
    site.unwrap_or_else(|| {
        Url::parse_with_params(SEARCH_ENGINE, [("q", typed)]).expect("a fixed address")
    })
}

/// The site an address is at, without `www.`.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}
