//! The notifications there are, and which applications are turned off.

use rd_interfaces::notifications::{ACTIONS, Notification};
use std::collections::{BTreeMap, BTreeSet};

const PER_APP: usize = 8;
const TITLE: usize = 64;
const TEXT: usize = 200;
const LABEL: usize = 24;

#[derive(Default)]
pub struct Notices {
    /// Newest first.
    shown: Vec<Notification>,
    blocked: BTreeSet<String>,
    /// Buttons pressed that their applications have not asked about, by user.
    pressed: BTreeMap<u32, Vec<(u32, u8)>>,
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
            pressed: BTreeMap::new(),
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
        new.actions.truncate(ACTIONS);
        for label in &mut new.actions {
            *label = line(label, LABEL);
        }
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

    /// The user pressed a button, which takes the notification away. Returns whether there
    /// was such a one.
    pub fn act(&mut self, uid: u32, id: u32, action: u8) -> bool {
        let there = self
            .shown
            .iter()
            .any(|n| n.uid == uid && n.id == id && usize::from(action) < n.actions.len());
        if !there {
            return false;
        }
        self.remove(uid, id);
        let kept = self.pressed.entry(uid).or_default();
        kept.retain(|&(of, _)| of != id);
        kept.push((id, action));
        // An application that never asks does not fill memory.
        if kept.len() > PER_APP {
            kept.remove(0);
        }
        true
    }

    /// The buttons pressed on a user's notifications since it last asked.
    pub fn take_pressed(&mut self, uid: u32) -> Vec<(u32, u8)> {
        self.pressed.remove(&uid).unwrap_or_default()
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
            actions: Vec::new(),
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

    #[test]
    fn a_pressed_button_is_told_once_to_its_application() {
        let mut notices = Notices::default();
        let mut new = notice(1, 7);
        new.actions = vec!["one".into(), "two\n".into(), "3".into(), "4".into()];
        assert!(notices.post(new));
        assert_eq!(notices.list()[0].actions, ["one", "two ", "3"]);
        assert!(!notices.act(1, 7, 3));
        assert!(!notices.act(2, 7, 0));
        assert!(notices.act(1, 7, 1));
        assert!(notices.list().is_empty());
        assert_eq!(notices.take_pressed(1), [(7, 1)]);
        assert!(notices.take_pressed(1).is_empty());
    }
}
