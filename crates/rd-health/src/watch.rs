//! When a boot counts as successful.

use std::time::{Duration, Instant};

/// How long everything has to stay up.
pub const SETTLE: Duration = Duration::from_secs(5);

/// Since when everything has been up, and which services there were then.
#[derive(Default)]
pub struct Watch {
    since: Option<(Instant, Vec<String>)>,
}

impl Watch {
    /// Takes what was seen at `now`: the registered services if the system says it is ready,
    /// otherwise `None`. Says whether that has held long enough.
    pub fn observe(&mut self, services: Option<Vec<String>>, now: Instant) -> bool {
        let Some(services) = services else {
            self.since = None;
            return false;
        };
        match &self.since {
            // A service that has gone starts the wait again; one that has come does not.
            Some((since, first)) if first.iter().all(|name| services.contains(name)) => {
                now.duration_since(*since) >= SETTLE
            }
            _ => {
                self.since = Some((now, services));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_that_goes_away_starts_the_wait_again() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let some = |names: &[&str]| Some(names.iter().map(|n| n.to_string()).collect());
        let mut watch = Watch::default();
        assert!(!watch.observe(some(&["a", "b"]), at(0)));
        assert!(!watch.observe(some(&["a"]), at(4)));
        assert!(!watch.observe(some(&["a"]), at(8)));
        assert!(watch.observe(some(&["a", "c"]), at(9)));
        assert!(!watch.observe(None, at(10)));
        assert!(!watch.observe(some(&["a"]), at(20)));
    }
}
