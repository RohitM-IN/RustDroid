//! Work applications leave to be done later, when each is due, and its file form. No I/O, so it
//! can be tested. Times are milliseconds since 1970.

use rd_interfaces::time::Work;

/// How many one application may have.
pub const MAX_PER_APP: usize = 16;
/// The most often work may repeat.
pub const MIN_PERIOD: u64 = 15 * 60 * 1000;
/// How long it may take before it counts as failed.
const LIMIT: u64 = 10 * 60 * 1000;
/// The wait after a first failure, doubled after each further one up to the longest.
const BACKOFF: u64 = 30_000;
const LONGEST: u64 = 60 * 60 * 1000;

/// What the device has just now.
#[derive(Debug, Clone, Copy, Default)]
pub struct Conditions {
    pub network: bool,
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Job {
    /// The application to start, and the user it ran as when it asked.
    app: String,
    uid: u32,
    id: u32,
    at: u64,
    /// Zero for work done once.
    every: u64,
    network: bool,
    charging: bool,
    failures: u32,
    /// When the application took it, if it is at it. Not kept: a restart starts it again.
    taken: Option<u64>,
    /// When the application was started for it.
    woken: Option<u64>,
}

impl Job {
    fn ready(&self, now: u64, has: Conditions) -> bool {
        self.taken.is_none()
            && self.at <= now
            && (!self.network || has.network)
            && (!self.charging || has.charging)
    }

    fn failed(&mut self, now: u64) {
        self.failures = self.failures.saturating_add(1);
        let wait = BACKOFF << (self.failures - 1).min(7);
        self.at = now.saturating_add(wait.min(LONGEST));
        (self.taken, self.woken) = (None, None);
    }
}

#[derive(Default)]
pub struct Jobs {
    list: Vec<Job>,
}

impl Jobs {
    /// Leaves `work` to be done, replacing the caller's of that ID. `false` if it has too many.
    pub fn schedule(&mut self, app: &str, uid: u32, work: Work, now: u64) -> bool {
        self.cancel(uid, work.id);
        if self.list.iter().filter(|j| j.uid == uid).count() >= MAX_PER_APP {
            return false;
        }
        let every = match work.every {
            0 => 0,
            every => every.max(MIN_PERIOD),
        };
        self.list.push(Job {
            app: app.into(),
            uid,
            id: work.id,
            at: now.saturating_add(work.after),
            every,
            network: work.network,
            charging: work.charging,
            failures: 0,
            taken: None,
            woken: None,
        });
        true
    }

    /// `true` if there was one.
    pub fn cancel(&mut self, uid: u32, id: u32) -> bool {
        let before = self.list.len();
        self.list.retain(|j| j.uid != uid || j.id != id);
        self.list.len() != before
    }

    /// Drops all the work of an application. `true` if it had any.
    pub fn cancel_all(&mut self, app: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|j| j.app != app);
        self.list.len() != before
    }

    /// Drops everything of an application that is gone.
    pub fn forget(&mut self, uid: u32) {
        self.list.retain(|j| j.uid != uid);
    }

    /// What `uid` is to do now, which it then has until the limit to finish.
    pub fn take(&mut self, uid: u32, now: u64, has: Conditions) -> Vec<u32> {
        let mine = self.list.iter_mut();
        let mine = mine.filter(|j| j.uid == uid && j.ready(now, has));
        mine.map(|j| {
            j.taken = Some(now);
            j.id
        })
        .collect()
    }

    /// What was taken is finished, well or not. `true` if it had been taken.
    pub fn finish(&mut self, uid: u32, id: u32, done: bool, now: u64) -> bool {
        let found = self
            .list
            .iter()
            .position(|j| j.uid == uid && j.id == id && j.taken.is_some());
        let Some(at) = found else {
            return false;
        };
        let job = &mut self.list[at];
        if !done {
            job.failed(now);
        } else if job.every == 0 {
            self.list.remove(at);
        } else {
            job.at = now.saturating_add(job.every);
            (job.failures, job.taken, job.woken) = (0, None, None);
        }
        true
    }

    /// Counts what has taken too long as failed. `true` if anything had.
    pub fn expire(&mut self, now: u64) -> bool {
        let late = |j: &Job| j.taken.is_some_and(|taken| now.abs_diff(taken) >= LIMIT);
        let mut any = false;
        for job in self.list.iter_mut().filter(|j| late(j)) {
            job.failed(now);
            any = true;
        }
        any
    }

    /// Whether any work whose time has come waits on the device's state.
    pub fn waits_on_the_device(&self, now: u64) -> bool {
        let waits = |j: &Job| j.ready(now, ALL) && (j.network || j.charging);
        self.list.iter().any(waits)
    }

    /// The applications to start now, with their users. One started for some work is not
    /// started for it again until the limit has passed.
    pub fn due(&self, now: u64, has: Conditions) -> Vec<(String, u32)> {
        let asleep = |j: &Job| j.woken.is_none_or(|woken| now.abs_diff(woken) >= LIMIT);
        let due = self.list.iter().filter(|j| j.ready(now, has) && asleep(j));
        let mut apps: Vec<_> = due.map(|j| (j.app.clone(), j.uid)).collect();
        apps.sort();
        apps.dedup();
        apps
    }

    /// The application of `uid` has been started for what was due.
    pub fn woke(&mut self, uid: u32, now: u64, has: Conditions) {
        for job in &mut self.list {
            if job.uid == uid && job.ready(now, has) {
                job.woken = Some(now);
            }
        }
    }

    /// One a line: `app uid id at every network charging failures`.
    pub fn serialize(&self) -> String {
        let line = |j: &Job| {
            let (network, charging) = (u8::from(j.network), u8::from(j.charging));
            format!(
                "{} {} {} {} {} {network} {charging} {}\n",
                j.app, j.uid, j.id, j.at, j.every, j.failures
            )
        };
        self.list.iter().map(line).collect()
    }

    /// Lines that cannot be read are left out.
    pub fn parse(text: &str) -> Self {
        let job = |line: &str| {
            let mut words = line.split(' ');
            Some(Job {
                app: words.next()?.into(),
                uid: words.next()?.parse().ok()?,
                id: words.next()?.parse().ok()?,
                at: words.next()?.parse().ok()?,
                every: words.next()?.parse().ok()?,
                network: words.next()? == "1",
                charging: words.next()? == "1",
                failures: words.next()?.parse().ok()?,
                taken: None,
                woken: None,
            })
        };
        Self {
            list: text.lines().filter_map(job).collect(),
        }
    }
}

/// A device with everything.
pub const ALL: Conditions = Conditions {
    network: true,
    charging: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Conditions = Conditions {
        network: false,
        charging: false,
    };

    fn work(id: u32, after: u64) -> Work {
        Work {
            id,
            after,
            every: 0,
            network: false,
            charging: false,
        }
    }

    #[test]
    fn work_is_done_once_and_then_forgotten() {
        let mut jobs = Jobs::default();
        assert!(jobs.schedule("a.a", 1, work(1, 100), 0));
        assert!(jobs.due(99, NOTHING).is_empty());
        assert_eq!(jobs.due(100, NOTHING), [("a.a".to_owned(), 1)]);
        jobs.woke(1, 100, NOTHING);
        assert!(jobs.due(101, NOTHING).is_empty());
        assert!(jobs.take(2, 101, NOTHING).is_empty());
        assert_eq!(jobs.take(1, 101, NOTHING), [1]);
        assert!(jobs.take(1, 102, NOTHING).is_empty());
        assert!(jobs.finish(1, 1, true, 103));
        assert!(!jobs.finish(1, 1, true, 104));
        assert!(jobs.serialize().is_empty());
    }

    #[test]
    fn work_waits_for_what_it_needs() {
        let mut jobs = Jobs::default();
        let needs = Work {
            network: true,
            charging: true,
            ..work(1, 0)
        };
        jobs.schedule("a.a", 1, needs, 0);
        assert!(jobs.waits_on_the_device(0));
        let online = Conditions {
            network: true,
            charging: false,
        };
        assert!(jobs.due(0, online).is_empty());
        assert!(jobs.take(1, 0, online).is_empty());
        assert_eq!(jobs.take(1, 0, ALL), [1]);
    }

    #[test]
    fn what_fails_or_takes_too_long_is_tried_again_later_each_time() {
        let mut jobs = Jobs::default();
        jobs.schedule("a.a", 1, work(1, 0), 0);
        jobs.take(1, 0, NOTHING);
        jobs.finish(1, 1, false, 0);
        assert!(jobs.take(1, BACKOFF - 1, NOTHING).is_empty());
        assert_eq!(jobs.take(1, BACKOFF, NOTHING), [1]);
        assert!(!jobs.expire(BACKOFF + LIMIT - 1));
        assert!(jobs.expire(BACKOFF + LIMIT));
        let again = BACKOFF + LIMIT + 2 * BACKOFF;
        assert!(jobs.take(1, again - 1, NOTHING).is_empty());
        assert_eq!(jobs.take(1, again, NOTHING), [1]);
    }

    #[test]
    fn repeating_work_is_due_again_and_not_too_often() {
        let mut jobs = Jobs::default();
        let often = Work {
            every: 1,
            ..work(1, 0)
        };
        jobs.schedule("a.a", 1, often, 0);
        jobs.take(1, 0, NOTHING);
        jobs.finish(1, 1, true, 5);
        assert!(jobs.take(1, 4 + MIN_PERIOD, NOTHING).is_empty());
        assert_eq!(jobs.take(1, 5 + MIN_PERIOD, NOTHING), [1]);
    }

    #[test]
    fn work_is_capped_cancelled_and_read_back() {
        let mut jobs = Jobs::default();
        for id in 0..MAX_PER_APP as u32 {
            assert!(jobs.schedule("a.a", 1, work(id, 5), 0));
        }
        assert!(!jobs.schedule("a.a", 1, work(99, 5), 0));
        assert!(jobs.schedule("a.a", 1, work(0, 9), 0));
        assert!(jobs.schedule("b.b", 2, work(99, 5), 0));
        let read = Jobs::parse(&format!("{}junk\n", jobs.serialize()));
        assert_eq!(read.list, jobs.list);
        assert!(jobs.cancel(2, 99));
        assert!(!jobs.cancel(2, 99));
        assert!(jobs.cancel_all("a.a"));
        assert!(jobs.serialize().is_empty());
    }
}
