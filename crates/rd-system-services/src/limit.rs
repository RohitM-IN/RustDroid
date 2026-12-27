//! How often each caller, or crashing program, may have a record kept.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

struct Bucket {
    left: u32,
    refilled: Instant,
    dropped: u64,
}

/// A token bucket for each key: `burst` at once, then one more every `every`.
pub struct Limiter<K> {
    burst: u32,
    every: Duration,
    buckets: BTreeMap<K, Bucket>,
}

impl<K: Ord> Limiter<K> {
    pub fn new(burst: u32, every: Duration) -> Self {
        Self {
            burst,
            every,
            buckets: BTreeMap::new(),
        }
    }

    /// `None` if this one is to be dropped. Otherwise how many were, since the last admitted.
    pub fn admit(&mut self, key: K, now: Instant) -> Option<u64> {
        let bucket = self.buckets.entry(key).or_insert(Bucket {
            left: self.burst,
            refilled: now,
            dropped: 0,
        });
        let waited = now.duration_since(bucket.refilled);
        let earned = (waited.as_nanos() / self.every.as_nanos()).min(self.burst.into()) as u32;
        if earned > 0 {
            bucket.left = (bucket.left + earned).min(self.burst);
            bucket.refilled = now;
        }
        if bucket.left == 0 {
            bucket.dropped += 1;
            return None;
        }
        bucket.left -= 1;
        Some(std::mem::take(&mut bucket.dropped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_caller_has_a_burst_and_then_a_rate() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut limit = Limiter::new(2, Duration::from_secs(10));
        assert_eq!(limit.admit(1, at(0)), Some(0));
        assert_eq!(limit.admit(1, at(0)), Some(0));
        assert_eq!(limit.admit(1, at(0)), None);
        assert_eq!(limit.admit(1, at(9)), None);
        assert_eq!(limit.admit(2, at(9)), Some(0));
        assert_eq!(limit.admit(1, at(10)), Some(2));
        assert_eq!(limit.admit(1, at(10)), None);
    }
}
