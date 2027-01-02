//! The notifications there are, and which applications are turned off.

use rd_interfaces::notifications::Notification;
use std::collections::BTreeSet;

const PER_APP: usize = 8;
const TITLE: usize = 64;
const TEXT: usize = 200;

#[derive(Default)]
pub struct Notices {
    /// Newest first.
    shown: Vec<Notification>,
    blocked: BTreeSet<String>,
}

/// One line of at most `most` characters.
fn line(text: &str, most: usize) -> String {
    let plain = text.chars().map(|c| if c.is_control() { ' ' } else { c });
    plain.take(most).collect()
}

impl Notices {
    /// From the lines of [`Self::serialize`].
    pub fn parse(blocked: &str) -> Self {
        let blocked = blocked.lines().filter(|l| !l.is_empty()).map(str::to_owned);
        Self {
            shown: Vec::new(),
            blocked: blocked.collect(),
        }
    }

    /// The applications turned off, one a line.
    pub fn serialize(&self) -> String {
        self.blocked.iter().map(|app| format!("{app}\n")).collect()
    }

    pub fn list(&self) -> &[Notification] {
        &self.shown
    }

    /// `false` if it is not shown: the application is turned off, or has too many.
    pub fn post(&mut self, mut new: Notification) -> bool {
        let same = |n: &Notification| n.uid == new.uid && n.id == new.id;
        let mine = |n: &&Notification| n.uid == new.uid && n.app == new.app;
        let others = self.shown.iter().filter(|n| mine(n) && !same(n));
        if self.blocked.contains(&new.app) || others.count() >= PER_APP {
            return false;
        }
        self.shown.retain(|n| !same(n));
        new.title = line(&new.title, TITLE);
        new.text = line(&new.text, TEXT);
        self.shown.insert(0, new);
        true
    }

    /// Returns whether it was there.
    pub fn remove(&mut self, uid: u32, id: u32) -> bool {
        self.retain(|n| n.uid != uid || n.id != id)
    }

    /// Keeps those that pass. Returns whether any went.
    pub fn retain(&mut self, keep: impl Fn(&Notification) -> bool) -> bool {
        let before = self.shown.len();
        self.shown.retain(|n| keep(n));
        self.shown.len() != before
    }

    pub fn block(&mut self, app: &str, blocked: bool) {
        if blocked {
            self.blocked.insert(app.to_owned());
            self.shown.retain(|n| n.app != app);
        } else {
            self.blocked.remove(app);
        }
    }

    pub fn blocked(&self, app: &str) -> bool {
        self.blocked.contains(app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(uid: u32, id: u32) -> Notification {
        Notification {
            app: format!("app.{uid}"),
            name: "App".into(),
            uid,
            id,
            title: "a\nb".into(),
            text: "x".repeat(TEXT + 1),
            ongoing: false,
            progress: None,
        }
    }

    #[test]
    fn newest_first_within_limits_and_none_from_those_turned_off() {
        let mut notices = Notices::default();
        for id in 0..PER_APP as u32 {
            assert!(notices.post(notice(1, id)));
        }
        assert!(!notices.post(notice(1, 100)));
        // Replacing is not one more.
        assert!(notices.post(notice(1, 0)));
        assert_eq!(notices.list()[0].id, 0);
        assert_eq!(notices.list()[0].title, "a b");
        assert_eq!(notices.list()[0].text.len(), TEXT);
        notices.block("app.1", true);
        assert!(notices.list().is_empty());
        assert!(!notices.post(notice(1, 0)));
        assert!(Notices::parse(&notices.serialize()).blocked("app.1"));
    }
}
