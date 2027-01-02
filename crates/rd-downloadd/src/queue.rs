//! The downloads there are: whose, how far each has got, and which to take up next.

use rd_interfaces::downloads::{Download, State};
use serde::{Deserialize, Serialize};

/// How many an application may have that are not finished.
const UNFINISHED: usize = 16;
/// How many are remembered for an application; the oldest finished one is forgotten first.
const REMEMBERED: usize = 32;
/// How many are fetched at once.
const AT_ONCE: usize = 3;
/// How many times one is tried while there is a network before it is given up.
const TRIES: u32 = 8;
const URL: usize = 2048;
/// Leaves room for a number and for what a file system allows a name.
const NAME: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u32,
    /// The application it is for.
    pub app: String,
    pub app_name: String,
    pub uid: u32,
    pub url: String,
    pub name: String,
    /// Names the version being fetched, so that the rest of it can be asked for.
    pub validator: Option<String>,
    pub done: u64,
    pub size: Option<u64>,
    /// `None` while it is not finished; empty once it is, or why it failed.
    pub ended: Option<String>,
    #[serde(skip)]
    pub running: bool,
    #[serde(skip)]
    pub failures: u32,
    /// Not to be tried before this time, in milliseconds.
    #[serde(skip)]
    pub after: u64,
}

impl Entry {
    pub fn shown(&self) -> Download {
        Download {
            id: self.id,
            url: self.url.clone(),
            name: self.name.clone(),
            done: self.done,
            size: self.size,
            state: match &self.ended {
                Some(why) if why.is_empty() => State::Done,
                Some(why) => State::Failed(why.clone()),
                None if self.running => State::Running,
                None => State::Waiting,
            },
        }
    }

    /// How far it has got, of 100, if the size is known.
    pub fn percent(&self) -> Option<u8> {
        let size = self.size.filter(|&size| size > 0)?;
        Some((self.done.min(size) * 100 / size) as u8)
    }
}

/// A name for a file: the one asked for, or the last part of the address's path. Never one that
/// leaves the folder or hides in it.
pub fn file_name(asked: &str, url: &str) -> String {
    let from_url = || {
        let path = url.split_once("://").map_or(url, |(_, rest)| rest);
        let path = path.split(['?', '#']).next().unwrap_or_default();
        path.split_once('/')
            .map_or("", |(_, path)| path.rsplit('/').next().unwrap_or_default())
    };
    let chosen = if asked.is_empty() { from_url() } else { asked };
    let mut name: String = chosen
        .chars()
        .map(|c| match c {
            '/' | '\\' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .skip_while(|&c| c == '.' || c == ' ')
        .collect();
    while name.len() > NAME {
        name.pop();
    }
    if name.is_empty() {
        return "download".into();
    }
    name
}

/// `name`, or it with the first number that no file has: `a (1).txt`.
pub fn unused(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ending) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    let mut numbered = (1u32..).map(|n| format!("{stem} ({n}){ending}"));
    numbered.find(|n| !taken(n)).unwrap_or_default()
}

#[derive(Default, Serialize, Deserialize)]
pub struct Queue {
    /// The number the last one was given.
    last: u32,
    /// Oldest first.
    #[serde(default)]
    entries: Vec<Entry>,
}

impl Queue {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.message().to_owned())
    }

    pub fn serialize(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&mut self, id: u32) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// Adds one, and says its number and which finished ones were forgotten to make room.
    pub fn add(
        &mut self,
        (app, app_name, uid): (&str, &str, u32),
        url: &str,
        name: &str,
    ) -> Result<u32, &'static str> {
        let web = url.starts_with("http://") || url.starts_with("https://");
        if !web || url.len() > URL || !url.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("that is not a web address");
        }
        let mine = || self.entries.iter().filter(|e| e.app == app);
        if mine().filter(|e| e.ended.is_none()).count() >= UNFINISHED {
            return Err("too many downloads");
        }
        if mine().count() >= REMEMBERED {
            let oldest = mine().find(|e| e.ended.is_some()).map(|e| e.id);
            self.entries.retain(|e| Some(e.id) != oldest);
        }
        self.last += 1;
        self.entries.push(Entry {
            id: self.last,
            app: app.to_owned(),
            app_name: app_name.to_owned(),
            uid,
            url: url.to_owned(),
            name: file_name(name, url),
            validator: None,
            done: 0,
            size: None,
            ended: None,
            running: false,
            failures: 0,
            after: 0,
        });
        Ok(self.last)
    }

    pub fn remove(&mut self, id: u32) -> Option<Entry> {
        let at = self.entries.iter().position(|e| e.id == id)?;
        Some(self.entries.remove(at))
    }

    /// Takes up those whose turn it is, and marks them running.
    pub fn start(&mut self, now: u64) -> Vec<Entry> {
        let running = self.entries.iter().filter(|e| e.running).count();
        let free = AT_ONCE.saturating_sub(running);
        let due = self.entries.iter_mut();
        let due = due.filter(|e| e.ended.is_none() && !e.running && e.after <= now);
        due.take(free)
            .map(|e| {
                e.running = true;
                e.clone()
            })
            .collect()
    }

    /// One that could not be fetched this time: to be tried later, or given up.
    pub fn retry(&mut self, id: u32, why: &str, now: u64) {
        if let Some(entry) = self.get(id) {
            entry.running = false;
            entry.failures += 1;
            entry.after = now + (5_000 << entry.failures.min(6));
            if entry.failures >= TRIES {
                entry.ended = Some(why.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: (&str, &str, u32) = ("com.example.a", "A", 10_100);

    #[test]
    fn a_name_stays_in_the_folder() {
        assert_eq!(file_name("", "https://a.test/x/map.pdf?v=2"), "map.pdf");
        assert_eq!(file_name("", "https://a.test"), "download");
        assert_eq!(file_name("", "https://a.test/dir/"), "download");
        assert_eq!(file_name("../../etc/passwd", ""), "_.._etc_passwd");
        assert_eq!(file_name(".hidden", ""), "hidden");
        assert!(file_name(&"é".repeat(200), "").len() <= NAME);
        let taken = |n: &str| n == "a.txt" || n == "a (1).txt";
        assert_eq!(unused("a.txt", taken), "a (2).txt");
    }

    #[test]
    fn a_few_run_at_once_and_one_that_fails_is_given_up_in_the_end() {
        let mut queue = Queue::default();
        for _ in 0..4 {
            queue.add(APP, "https://a.test/f", "").unwrap();
        }
        assert_eq!(queue.start(0).len(), AT_ONCE);
        assert!(queue.start(0).is_empty());
        queue.retry(1, "no", 0);
        assert_eq!(queue.start(0).iter().map(|e| e.id).collect::<Vec<_>>(), [4]);
        for _ in 1..TRIES {
            queue.retry(1, "no", 0);
        }
        assert_eq!(queue.entries()[0].shown().state, State::Failed("no".into()));
    }

    #[test]
    fn what_is_kept_is_limited_and_survives_a_restart() {
        let mut queue = Queue::default();
        assert!(queue.add(APP, "file:///etc/passwd", "").is_err());
        assert!(queue.add(APP, "http://a.test/\r\n", "").is_err());
        for _ in 0..UNFINISHED {
            queue.add(APP, "https://a.test/f", "").unwrap();
        }
        assert!(queue.add(APP, "https://a.test/f", "").is_err());
        queue.start(0);
        let again = Queue::parse(&queue.serialize()).unwrap();
        assert_eq!(again.entries().len(), UNFINISHED);
        assert!(again.entries().iter().all(|e| !e.running));
    }
}
