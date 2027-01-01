//! What the user has decided, and the question now open. No I/O, so it can be tested.
//!
//! As on Android: a permission can be allowed, allowed this once, or refused. A first refusal
//! leaves the application free to ask again; after a second it is not asked any more.

use rd_interfaces::permissions::{Answer, Ask, Choice, INTERNET, State};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Refusals after which the user is not asked again.
const REFUSALS: u8 = 2;
/// How long "allow one time" lasts once the application has left the screen.
pub const ONCE_LASTS: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
enum Kept {
    Allowed,
    Refused(u8),
}

struct Once {
    id: String,
    left: Option<Instant>,
}

/// Decisions are kept by user ID. IDs are never reused, so one application cannot come to hold
/// what was granted to another.
#[derive(Default)]
pub struct Grants {
    kept: BTreeMap<(u32, String), Kept>,
    /// Given for this use only, and never written down.
    once: BTreeMap<(u32, String), Once>,
    pending: Option<Ask>,
    /// How long "allow one time" lasts, if not [`ONCE_LASTS`]: for the boot test.
    once_lasts: Option<Duration>,
}

impl Grants {
    pub fn set_once_lasts(&mut self, lasts: Duration) {
        self.once_lasts = Some(lasts);
    }

    /// Lines of `uid permission allowed` or `uid permission refused N`. Anything else grants
    /// nothing.
    pub fn parse(text: &str) -> Self {
        let kept = text
            .lines()
            .filter_map(|line| {
                let mut words = line.split(' ');
                let uid = words.next()?.parse().ok()?;
                let permission = words.next()?.to_owned();
                let kept = match words.next()? {
                    "allowed" => Kept::Allowed,
                    "refused" => Kept::Refused(words.next()?.parse().ok()?),
                    _ => return None,
                };
                Some(((uid, permission), kept))
            })
            .collect();
        Self {
            kept,
            ..Self::default()
        }
    }

    pub fn serialize(&self) -> String {
        self.kept
            .iter()
            .map(|((uid, permission), kept)| match kept {
                Kept::Allowed => format!("{uid} {permission} allowed\n"),
                Kept::Refused(times) => format!("{uid} {permission} refused {times}\n"),
            })
            .collect()
    }

    pub fn state(&self, uid: u32, permission: &str) -> State {
        let key = (uid, permission.to_owned());
        let asking = self
            .pending
            .as_ref()
            .is_some_and(|a| a.uid == uid && a.permission == permission);
        match self.kept.get(&key) {
            Some(Kept::Allowed) => State::Granted,
            _ if self.once.contains_key(&key) => State::Once,
            _ if asking => State::Asking,
            Some(Kept::Refused(_)) => State::Denied,
            // Given at install, as on Android. It is meant to be for verified applications only, but
            // how to verify one is not decided, so for now every application has it.
            None if permission == INTERNET => State::Granted,
            None => State::Undecided,
        }
    }

    pub fn granted(&self, uid: u32, permission: &str) -> bool {
        matches!(self.state(uid, permission), State::Granted | State::Once)
    }

    pub fn pending(&self) -> Option<&Ask> {
        self.pending.as_ref()
    }

    /// Puts a question to the user, if there is reason to and none is open. Returns how things
    /// stand, which is `Asking` if the question is now open.
    pub fn ask(&mut self, ask: Ask) -> State {
        let refused = matches!(
            self.kept.get(&(ask.uid, ask.permission.clone())),
            Some(&Kept::Refused(times)) if times >= REFUSALS
        );
        let (uid, permission) = (ask.uid, ask.permission.clone());
        if self.pending.is_none() && !refused && !self.granted(uid, &permission) {
            self.pending = Some(ask);
        }
        self.state(uid, &permission)
    }

    /// Closes the question unanswered, so that it is put again another time.
    pub fn withdraw(&mut self) {
        self.pending = None;
    }

    /// The user's answer to the open question. Returns whether that was the open one.
    pub fn answer(&mut self, uid: u32, permission: &str, answer: Answer) -> bool {
        let Some(ask) = self
            .pending
            .take_if(|a| a.uid == uid && a.permission == permission)
        else {
            return false;
        };
        let key = (uid, ask.permission);
        match answer {
            Answer::Always => {
                self.kept.insert(key, Kept::Allowed);
            }
            Answer::Once => {
                let once = Once {
                    id: ask.id,
                    left: None,
                };
                // Allowing, even once, forgets earlier refusals.
                self.kept.remove(&key);
                self.once.insert(key, once);
            }
            Answer::Deny => {
                let times = match self.kept.get(&key) {
                    Some(&Kept::Refused(times)) => times.saturating_add(1),
                    _ => 1,
                };
                self.kept.insert(key, Kept::Refused(times));
            }
        }
        true
    }

    /// The user's choice in Settings, which replaces whatever was there.
    pub fn set(&mut self, uid: u32, permission: &str, choice: Choice) {
        let key = (uid, permission.to_owned());
        self.once.remove(&key);
        match choice {
            Choice::Allow => self.kept.insert(key, Kept::Allowed),
            Choice::Ask => self.kept.remove(&key),
            Choice::Deny => self.kept.insert(key, Kept::Refused(REFUSALS)),
        };
    }

    /// Takes back what was given for one use, once that use is over. `foreground` is the
    /// application on screen.
    pub fn expire(&mut self, foreground: Option<&str>, now: Instant) {
        let lasts = self.once_lasts.unwrap_or(ONCE_LASTS);
        self.once.retain(|_, once| {
            if foreground == Some(once.id.as_str()) {
                once.left = None;
                return true;
            }
            now.duration_since(*once.left.get_or_insert(now)) < lasts
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "storage-info";

    fn ask(uid: u32) -> Ask {
        Ask {
            uid,
            id: "a.a".into(),
            name: "A".into(),
            permission: P.into(),
        }
    }

    #[test]
    fn the_network_is_given_until_taken_away() {
        let mut grants = Grants::default();
        assert!(grants.granted(1, INTERNET));
        grants.set(1, INTERNET, Choice::Deny);
        assert_eq!(grants.state(1, INTERNET), State::Denied);
        assert!(!Grants::parse(&grants.serialize()).granted(1, INTERNET));
        grants.set(1, INTERNET, Choice::Allow);
        assert!(grants.granted(1, INTERNET));
    }

    #[test]
    fn one_question_at_a_time_and_a_second_refusal_is_final() {
        let mut grants = Grants::default();
        assert_eq!(grants.ask(ask(1)), State::Asking);
        assert_eq!(grants.ask(ask(2)), State::Undecided);
        assert!(!grants.answer(2, P, Answer::Always));

        assert!(grants.answer(1, P, Answer::Deny));
        assert_eq!(grants.state(1, P), State::Denied);
        assert_eq!(grants.ask(ask(1)), State::Asking);
        grants.answer(1, P, Answer::Deny);
        assert_eq!(grants.ask(ask(1)), State::Denied);
        assert!(grants.pending().is_none());
    }

    #[test]
    fn once_ends_after_the_application_has_been_away() {
        let mut grants = Grants::default();
        grants.ask(ask(1));
        grants.answer(1, P, Answer::Deny);
        grants.ask(ask(1));
        grants.answer(1, P, Answer::Once);
        assert_eq!(grants.state(1, P), State::Once);
        assert!(Grants::parse(&grants.serialize()).state(1, P) == State::Undecided);

        let start = Instant::now();
        grants.expire(Some("a.a"), start + ONCE_LASTS * 2);
        grants.expire(None, start);
        grants.expire(None, start + ONCE_LASTS / 2);
        assert!(grants.granted(1, P));
        grants.expire(None, start + ONCE_LASTS);
        assert_eq!(grants.state(1, P), State::Undecided);
    }

    #[test]
    fn settings_choices_are_kept_and_damage_grants_nothing() {
        let mut grants = Grants::default();
        grants.set(1, P, Choice::Allow);
        grants.set(2, P, Choice::Deny);
        let mut read = Grants::parse(&grants.serialize());
        assert_eq!(read.state(1, P), State::Granted);
        assert_eq!(read.ask(ask(2)), State::Denied);
        read.set(2, P, Choice::Ask);
        assert_eq!(read.ask(ask(2)), State::Asking);

        let damaged = Grants::parse("x y allowed\n1 storage-info maybe\n1\n1 storage-info refused");
        assert!(!damaged.granted(1, P));
    }
}
