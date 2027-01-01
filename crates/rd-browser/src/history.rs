//! The sites last visited, newest first, kept from one run to the next.

use crate::address::host;
use std::fs;

/// Where they are kept: a line each, the address, a tab, the title.
const KEPT: &str = "/data/rd-browser/recent";
/// How many are kept.
const MOST: usize = 3;

#[derive(Clone, PartialEq)]
pub struct Site {
    pub title: String,
    pub url: String,
}

#[derive(Clone, PartialEq)]
pub struct History {
    sites: Vec<Site>,
}

impl History {
    /// What was kept, or nothing.
    pub fn load() -> Self {
        let kept = fs::read_to_string(KEPT).unwrap_or_default();
        let sites = kept
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .take(MOST)
            .map(|(url, title)| Site {
                url: url.into(),
                title: title.into(),
            })
            .collect();
        Self { sites }
    }

    pub fn sites(&self) -> &[Site] {
        &self.sites
    }

    /// Forgets them all.
    pub fn clear(&mut self) {
        self.sites.clear();
        self.save();
        println!("[BROWSER] recent sites cleared");
    }

    /// Puts a page at the head of the list, and keeps the list.
    pub fn visit(&mut self, title: &str, url: &str) {
        let title: String = title.chars().filter(|c| !c.is_control()).collect();
        let title = if title.is_empty() { host(url) } else { title };
        let site = Site {
            title,
            url: url.into(),
        };
        if self.sites.first() == Some(&site) {
            return;
        }
        // One page may go by several addresses.
        self.sites
            .retain(|o| o.url != url && (o.title != site.title || host(&o.url) != host(url)));
        self.sites.insert(0, site);
        self.sites.truncate(MOST);
        self.save();
    }

    fn save(&self) {
        let text: String = self
            .sites
            .iter()
            .map(|s| format!("{}\t{}\n", s.url, s.title))
            .collect();
        if let Err(error) = fs::write(KEPT, text) {
            println!("[BROWSER] cannot keep the recent sites: {error}");
        }
    }
}
