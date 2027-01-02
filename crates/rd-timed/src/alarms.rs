//! The alarms, when each is due, and their file form. Times are milliseconds since 1970.

use std::collections::BTreeMap;

/// How many one application may have.
pub const MAX_PER_APP: usize = 16;
/// The least time between two openings of one application, so that it cannot hold the screen.
const GAP: u64 = 10_000;

#[derive(Debug, Clone, PartialEq)]
struct Alarm {
    /// The application to open, and the user it ran as when it asked.
    app: String,
    uid: u32,
    id: u32,
    at: u64,
    /// The application has been opened for it, but has not yet asked.
    rung: bool,
}

/// Every alarm. Each belongs to a user, and is only reached through that user.
#[derive(Default)]
pub struct Alarms {
    list: Vec<Alarm>,
    /// When each user's application was last opened.
    woken: BTreeMap<u32, u64>,
}

impl Alarms {
    /// Sets the alarm `id` of `uid`, replacing one of that ID. `false` if it has too many.
    pub fn set(&mut self, app: &str, uid: u32, id: u32, at: u64) -> bool {
        self.cancel(uid, id);
        if self.list.iter().filter(|a| a.uid == uid).count() >= MAX_PER_APP {
            // One that has gone off makes way, if the application never asked about it.
            let Some(old) = self.list.iter().position(|a| a.uid == uid && a.rung) else {
                return false;
            };
            self.list.remove(old);
        }
        self.list.push(Alarm {
            app: app.into(),
            uid,
            id,
            at,
            rung: false,
        });
        true
    }

    /// `true` if there was one.
    pub fn cancel(&mut self, uid: u32, id: u32) -> bool {
        let before = self.list.len();
        self.list.retain(|a| a.uid != uid || a.id != id);
        self.list.len() != before
    }

    /// The ID and time of each alarm of `uid`.
    pub fn of(&self, uid: u32) -> Vec<(u32, u64)> {
        let mine = self.list.iter().filter(|a| a.uid == uid);
        mine.map(|a| (a.id, a.at)).collect()
    }

    /// The alarms of `uid` that have gone off, which are then forgotten.
    pub fn take_fired(&mut self, uid: u32, now: u64) -> Vec<u32> {
        let fired = |a: &Alarm| a.uid == uid && a.at <= now;
        let taken = self
            .list
            .iter()
            .filter(|a| fired(a))
            .map(|a| a.id)
            .collect();
        self.list.retain(|a| !fired(a));
        taken
    }

    /// The applications to open now, with their users.
    pub fn due(&self, now: u64) -> Vec<(String, u32)> {
        let rested = |uid| {
            self.woken
                .get(&uid)
                .is_none_or(|&last| now.abs_diff(last) >= GAP)
        };
        let due = self.list.iter();
        let due = due.filter(|a| !a.rung && a.at <= now && rested(a.uid));
        let apps: BTreeMap<u32, &str> = due.map(|a| (a.uid, a.app.as_str())).collect();
        apps.into_iter()
            .map(|(uid, app)| (app.into(), uid))
            .collect()
    }

    /// The application of `uid` has been opened for what was due.
    pub fn woke(&mut self, uid: u32, now: u64) {
        for alarm in &mut self.list {
            alarm.rung |= alarm.uid == uid && alarm.at <= now;
        }
        self.woken.insert(uid, now);
    }

    /// When the first of those that have not gone off does.
    pub fn next(&self) -> Option<u64> {
        let due = self.list.iter().filter(|a| !a.rung);
        due.map(|a| a.at).min()
    }

    /// Drops every alarm of an application. `true` if it had any.
    pub fn cancel_all(&mut self, app: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|a| a.app != app);
        self.list.len() != before
    }

    /// Drops everything of an application that is gone.
    pub fn forget(&mut self, uid: u32) {
        self.list.retain(|a| a.uid != uid);
        self.woken.remove(&uid);
    }

    /// One alarm a line: `app uid id at rung`.
    pub fn serialize(&self) -> String {
        let line = |a: &Alarm| {
            let rung = u8::from(a.rung);
            format!("{} {} {} {} {rung}\n", a.app, a.uid, a.id, a.at)
        };
        self.list.iter().map(line).collect()
    }

    /// Lines that cannot be read are left out.
    pub fn parse(text: &str) -> Self {
        let alarm = |line: &str| {
            let mut words = line.split(' ');
            Some(Alarm {
                app: words.next()?.into(),
                uid: words.next()?.parse().ok()?,
                id: words.next()?.parse().ok()?,
                at: words.next()?.parse().ok()?,
                rung: words.next()? == "1",
            })
        };
        Self {
            list: text.lines().filter_map(alarm).collect(),
            woken: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_application_reaches_only_its_own_alarms() {
        let mut alarms = Alarms::default();
        assert!(alarms.set("a.a", 1, 7, 100));
        assert!(alarms.set("b.b", 2, 7, 200));
        assert!(!alarms.cancel(2, 8));
        assert!(alarms.cancel(2, 7));
        assert_eq!(alarms.of(1), [(7, 100)]);
        assert!(alarms.take_fired(2, 500).is_empty());
        assert_eq!(alarms.take_fired(1, 500), [7]);
        assert!(alarms.of(1).is_empty());
    }

    #[test]
    fn a_force_stopped_application_loses_its_alarms() {
        let mut alarms = Alarms::default();
        alarms.set("a.a", 1, 1, 100);
        alarms.set("b.b", 2, 1, 100);
        assert!(alarms.cancel_all("a.a"));
        assert!(!alarms.cancel_all("a.a"));
        assert_eq!(alarms.due(100), [("b.b".to_owned(), 2)]);
    }

    #[test]
    fn a_due_alarm_opens_its_application_once() {
        let mut alarms = Alarms::default();
        alarms.set("a.a", 1, 1, 100);
        alarms.set("a.a", 1, 2, 100);
        assert!(alarms.due(99).is_empty());
        assert_eq!(alarms.due(100), [("a.a".to_owned(), 1)]);
        alarms.woke(1, 100);
        assert!(alarms.due(100_000).is_empty());
        assert_eq!(alarms.take_fired(1, 100), [1, 2]);
    }

    #[test]
    fn an_application_is_not_opened_again_at_once() {
        let mut alarms = Alarms::default();
        alarms.set("a.a", 1, 1, 100);
        alarms.woke(1, 100);
        alarms.set("a.a", 1, 2, 101);
        assert!(alarms.due(101).is_empty());
        assert_eq!(alarms.due(100 + GAP).len(), 1);
    }

    #[test]
    fn alarms_are_capped_and_one_can_be_set_again() {
        let mut alarms = Alarms::default();
        for id in 0..MAX_PER_APP as u32 {
            assert!(alarms.set("a.a", 1, id, 100 + u64::from(id)));
        }
        assert!(!alarms.set("a.a", 1, 99, 100));
        assert!(alarms.set("a.a", 1, 0, 500));
        assert!(alarms.set("b.b", 2, 99, 100));
        // Once some have gone off, they make way.
        alarms.woke(1, 101);
        assert!(alarms.set("a.a", 1, 99, 100));
        assert_eq!(alarms.of(1).len(), MAX_PER_APP);
    }

    #[test]
    fn alarms_are_read_back_as_they_were_kept() {
        let mut alarms = Alarms::default();
        alarms.set("a.a", 1, 1, 100);
        alarms.set("b.b", 2, 3, 200);
        alarms.woke(1, 100);
        let read = Alarms::parse(&format!("{}junk\n", alarms.serialize()));
        assert_eq!(read.list, alarms.list);
    }
}
