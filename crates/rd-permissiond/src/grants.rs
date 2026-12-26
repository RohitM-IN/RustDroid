//! What the user has decided, and the question now open. No I/O, so it can be tested.

use rd_interfaces::permissions::{Ask, State};
use std::collections::BTreeMap;

/// Decisions are kept by user ID. IDs are never reused, so one application cannot come to hold
/// what was granted to another.
#[derive(Default)]
pub struct Grants {
    decided: BTreeMap<(u32, String), bool>,
    pending: Option<Ask>,
}

impl Grants {
    /// Lines of `uid permission yes|no`. A line that is not one grants nothing.
    pub fn parse(text: &str) -> Self {
        let decided = text
            .lines()
            .filter_map(|line| {
                let mut words = line.split(' ');
                let uid = words.next()?.parse().ok()?;
                let permission = words.next()?.to_owned();
                let allowed = match words.next()? {
                    "yes" => true,
                    "no" => false,
                    _ => return None,
                };
                Some(((uid, permission), allowed))
            })
            .collect();
        Self {
            decided,
            pending: None,
        }
    }

    pub fn serialize(&self) -> String {
        self.decided
            .iter()
            .map(|((uid, permission), &allowed)| {
                let answer = if allowed { "yes" } else { "no" };
                format!("{uid} {permission} {answer}\n")
            })
            .collect()
    }

    pub fn state(&self, uid: u32, permission: &str) -> State {
        match self.decided.get(&(uid, permission.to_owned())) {
            Some(true) => State::Granted,
            Some(false) => State::Denied,
            None => State::Undecided,
        }
    }

    pub fn pending(&self) -> Option<&Ask> {
        self.pending.as_ref()
    }

    /// Puts a question to the user, unless one is open already. It returns whether it did.
    pub fn ask(&mut self, ask: Ask) -> bool {
        let free =
            self.pending.is_none() && self.state(ask.uid, &ask.permission) == State::Undecided;
        if free {
            self.pending = Some(ask);
        }
        free
    }

    /// Closes the question unanswered, so that it is put again another time.
    pub fn withdraw(&mut self) {
        self.pending = None;
    }

    pub fn decide(&mut self, uid: u32, permission: &str, allowed: bool) {
        self.decided.insert((uid, permission.to_owned()), allowed);
        if self
            .pending
            .as_ref()
            .is_some_and(|a| a.uid == uid && a.permission == permission)
        {
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(uid: u32) -> Ask {
        Ask {
            uid,
            id: "a.a".into(),
            name: "A".into(),
            permission: "storage-info".into(),
        }
    }

    #[test]
    fn one_question_at_a_time_and_answers_last() {
        let mut grants = Grants::default();
        assert!(grants.ask(ask(10_100)));
        assert!(!grants.ask(ask(10_101)));
        grants.decide(10_100, "storage-info", true);
        assert!(grants.pending().is_none());
        assert!(!grants.ask(ask(10_100)));

        grants.decide(10_101, "storage-info", false);
        let read = Grants::parse(&grants.serialize());
        assert_eq!(read.state(10_100, "storage-info"), State::Granted);
        assert_eq!(read.state(10_101, "storage-info"), State::Denied);
        assert_eq!(read.state(10_100, "network-state"), State::Undecided);
    }

    #[test]
    fn a_damaged_file_grants_nothing() {
        let grants = Grants::parse("x y yes\n10100 storage-info maybe\n10100\n");
        assert_eq!(grants.state(10_100, "storage-info"), State::Undecided);
    }
}
