//! Which notifications are new, and so are to be heard and seen to arrive.

use rd_interfaces::notifications::Notification;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// How soon one application may be heard from again.
const AGAIN: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Alerts {
    /// Those there at the last look, by user, ID and whether still going on. None before the
    /// first.
    seen: Option<BTreeSet<(u32, u32, bool)>>,
    heard: BTreeMap<u32, Instant>,
}

impl Alerts {
    /// The newest of `list`, which is newest first, if it was not there before. One changed
    /// in place, one going on, and one of an application just heard from are not; one that
    /// was going on and has finished is.
    pub fn arrived<'a>(
        &mut self,
        list: &'a [Notification],
        now: Instant,
    ) -> Option<&'a Notification> {
        let there = list.iter().map(|n| (n.uid, n.id, n.ongoing)).collect();
        // Those there when the bar started have already arrived.
        let before = self.seen.replace(there)?;
        let new = list
            .iter()
            .find(|n| !n.ongoing && !before.contains(&(n.uid, n.id, n.ongoing)))?;
        let lately = |at: &Instant| now.duration_since(*at) < AGAIN;
        if self.heard.get(&new.uid).is_some_and(lately) {
            return None;
        }
        self.heard.insert(new.uid, now);
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_one_arrives_and_no_application_too_often() {
        let notice = |id| Notification {
            app: "a".into(),
            name: "A".into(),
            uid: 10_100,
            id,
            title: String::new(),
            text: String::new(),
            ongoing: false,
            progress: None,
            actions: Vec::new(),
        };
        let (mut alerts, now) = (Alerts::default(), Instant::now());
        assert_eq!(alerts.arrived(&[notice(1)], now), None);
        assert_eq!(alerts.arrived(&[notice(1)], now), None);
        let two = [notice(2), notice(1)];
        assert_eq!(alerts.arrived(&two, now), Some(&two[0]));
        assert_eq!(alerts.arrived(&[notice(3)], now + AGAIN / 2), None);
        let four = [notice(4)];
        assert_eq!(alerts.arrived(&four, now + AGAIN), Some(&four[0]));
        let going = [Notification {
            ongoing: true,
            ..notice(5)
        }];
        assert_eq!(alerts.arrived(&going, now + AGAIN * 2), None);
        let done = [notice(5)];
        assert_eq!(alerts.arrived(&done, now + AGAIN * 2), Some(&done[0]));
    }
}
