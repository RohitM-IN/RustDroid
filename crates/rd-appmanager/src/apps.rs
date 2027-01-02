//! Which applications are running and which one is on screen. No I/O, so it can be tested.

use rd_interfaces::apps::system_uid;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// An application left this long in the background is stopped.
pub const BACKGROUND_LIMIT: Duration = Duration::from_secs(5 * 60);
/// How many used lately are remembered.
const RECENT: usize = 8;

struct App {
    uid: u32,
    /// When it left the screen, if it has.
    left: Option<Instant>,
}

/// Something left for one application until it is on screen and asks, given once.
pub struct Handover<T = String>(Option<(String, T)>);

impl<T> Default for Handover<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Handover<T> {
    /// Replaces whatever was waiting.
    pub fn put(&mut self, id: String, what: T) {
        self.0 = Some((id, what));
    }

    /// What waits for the application on screen.
    pub fn take(&mut self, front: Option<&str>) -> Option<T> {
        let (id, _) = self.0.as_ref()?;
        if front != Some(id.as_str()) {
            return None;
        }
        self.0.take().map(|(_, what)| what)
    }
}

/// The system's own applications are always running, so only ever shown or hidden.
#[derive(Default)]
pub struct Apps {
    running: BTreeMap<String, App>,
    foreground: Option<String>,
    /// What each was showing when it left the screen. Outlives the program, not a restart of
    /// the device.
    saved: BTreeMap<String, Vec<u8>>,
    /// The applications used lately, the last one first.
    recent: Vec<String>,
    /// An application stopped sooner than the others, for the boot test.
    soon: Option<(String, Duration)>,
}

impl Apps {
    /// Stops this application once it has been in the background for `after`.
    pub fn forget_soon(&mut self, id: String, after: Duration) {
        self.soon = Some((id, after));
    }

    /// The user whose windows belong on screen, if any application's do.
    pub fn foreground_uid(&self) -> Option<u32> {
        let id = self.foreground.as_deref()?;
        system_uid(id).or_else(|| self.running.get(id).map(|a| a.uid))
    }

    /// The application on screen.
    pub fn foreground(&self) -> Option<&str> {
        self.foreground.as_deref()
    }

    /// Puts an application, which is running as `uid`, on screen.
    pub fn open(&mut self, id: &str, uid: u32, now: Instant) {
        self.home(now);
        if system_uid(id).is_none() {
            self.running.insert(id.into(), App { uid, left: None });
        }
        self.foreground = Some(id.into());
        self.recent.retain(|other| other != id);
        self.recent.insert(0, id.into());
        self.recent.truncate(RECENT);
    }

    /// An application, which is running as `uid`, has been started to work in the background.
    /// Its time there starts again.
    pub fn work(&mut self, id: &str, uid: u32, now: Instant) {
        if system_uid(id).is_none() && self.foreground.as_deref() != Some(id) {
            let left = Some(now);
            self.running.insert(id.into(), App { uid, left });
        }
    }

    /// Sends whatever is on screen to the background.
    pub fn home(&mut self, now: Instant) {
        if let Some(id) = self.foreground.take()
            && let Some(app) = self.running.get_mut(&id)
        {
            app.left = Some(now);
        }
    }

    /// The application running as `uid`.
    pub fn running_as(&self, uid: u32) -> Option<String> {
        let found = self.running.iter().find(|(_, app)| app.uid == uid);
        found.map(|(id, _)| id.clone())
    }

    /// Keeps what an application was showing; nothing forgets it.
    pub fn save(&mut self, id: &str, state: Vec<u8>) {
        if state.is_empty() {
            self.saved.remove(id);
        } else {
            self.saved.insert(id.into(), state);
        }
    }

    pub fn take(&mut self, id: &str) -> Option<Vec<u8>> {
        self.saved.remove(id)
    }

    /// The applications used lately, the last one first, and the user of each that is running.
    pub fn recent(&self) -> Vec<(String, u32)> {
        let uid = |id: &String| system_uid(id).or_else(|| self.running.get(id).map(|a| a.uid));
        let each = self.recent.iter();
        each.map(|id| (id.clone(), uid(id).unwrap_or(0))).collect()
    }

    /// Takes one off the list, and out of what is running and saved.
    pub fn forget(&mut self, id: &str) {
        self.recent.retain(|other| other != id);
        self.running.remove(id);
        self.saved.remove(id);
        if self.foreground.as_deref() == Some(id) {
            self.foreground = None;
        }
    }

    /// Takes in what is really running and installed, and returns what should be stopped.
    pub fn reconcile(
        &mut self,
        running: &[String],
        installed: &[String],
        now: Instant,
    ) -> Vec<String> {
        // Those that exited by themselves.
        self.running.retain(|id, _| running.contains(id));
        self.saved.retain(|id, _| installed.contains(id));
        let there = |id: &String| system_uid(id).is_some() || installed.contains(id);
        self.recent.retain(there);
        let expired = |id: &String, app: &App| {
            let limit = match &self.soon {
                Some((soon, after)) if soon == id => *after,
                _ => BACKGROUND_LIMIT,
            };
            app.left
                .is_some_and(|left| now.duration_since(left) >= limit)
        };
        let stop: Vec<String> = running
            .iter()
            .filter(|&id| {
                !installed.contains(id) || self.running.get(id).is_none_or(|app| expired(id, app))
            })
            .cloned()
            .collect();
        self.running.retain(|id, _| !stop.contains(id));
        if let Some(id) = &self.foreground
            && system_uid(id).is_none()
            && !self.running.contains_key(id)
        {
            self.foreground = None;
        }
        stop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::apps::SETTINGS;
    use rd_interfaces::ids;

    fn ids_of(list: &[&str]) -> Vec<String> {
        list.iter().map(|&s| s.to_owned()).collect()
    }

    #[test]
    fn one_application_is_on_screen_and_the_others_wait() {
        let now = Instant::now();
        let mut apps = Apps::default();
        apps.open("a.a", 10_100, now);
        assert_eq!(apps.foreground_uid(), Some(10_100));
        apps.open(SETTINGS, ids::SETTINGS, now);
        assert_eq!(apps.foreground_uid(), Some(ids::SETTINGS));
        apps.home(now);
        assert_eq!(apps.foreground_uid(), None);

        let both = ids_of(&["a.a"]);
        assert!(apps.reconcile(&both, &both, now).is_empty());
        let later = now + BACKGROUND_LIMIT;
        assert_eq!(apps.reconcile(&both, &both, later), both);
    }

    #[test]
    fn those_used_lately_are_listed_until_forgotten() {
        let now = Instant::now();
        let mut apps = Apps::default();
        apps.open("a.a", 10_100, now);
        apps.open("b.b", 10_101, now);
        apps.open("a.a", 10_100, now);
        let listed = [("a.a".to_owned(), 10_100), ("b.b".to_owned(), 10_101)];
        assert_eq!(apps.recent(), listed);
        // One that has ended is still listed, with no user to take a picture of.
        apps.reconcile(&ids_of(&["a.a"]), &ids_of(&["a.a", "b.b"]), now);
        assert_eq!(apps.recent()[1], ("b.b".to_owned(), 0));
        apps.forget("a.a");
        assert_eq!(apps.foreground(), None);
        apps.reconcile(&[], &[], now);
        assert!(apps.recent().is_empty());
    }

    #[test]
    fn work_starts_an_application_without_showing_it() {
        let now = Instant::now();
        let mut apps = Apps::default();
        apps.open("a.a", 10_100, now);
        apps.work("b.b", 10_101, now);
        assert_eq!(apps.foreground(), Some("a.a"));
        assert_eq!(apps.running_as(10_101), Some("b.b".into()));
        // The one on screen stays there.
        apps.work("a.a", 10_100, now);
        assert_eq!(apps.foreground(), Some("a.a"));
        let both = ids_of(&["a.a", "b.b"]);
        assert_eq!(
            apps.reconcile(&both, &both, now + BACKGROUND_LIMIT),
            ["b.b"]
        );
    }

    #[test]
    fn what_is_handed_over_goes_once_to_the_one_it_is_for() {
        let mut waiting: Handover = Handover::default();
        waiting.put("a.a".into(), "text".into());
        assert_eq!(waiting.take(Some("b.b")), None);
        assert_eq!(waiting.take(None), None);
        assert_eq!(waiting.take(Some("a.a")), Some("text".into()));
        assert_eq!(waiting.take(Some("a.a")), None);
    }

    #[test]
    fn what_was_showing_outlives_the_program_and_is_given_once() {
        let now = Instant::now();
        let mut apps = Apps::default();
        apps.open("a.a", 10_100, now);
        let id = apps.running_as(10_100).unwrap();
        apps.save(&id, vec![1]);
        assert!(apps.reconcile(&[], &ids_of(&["a.a"]), now).is_empty());
        assert_eq!(apps.take(&id), Some(vec![1]));
        assert_eq!(apps.take(&id), None);
        apps.save(&id, vec![1]);
        apps.reconcile(&[], &[], now);
        assert_eq!(apps.take(&id), None);
    }

    #[test]
    fn exited_and_removed_applications_are_forgotten() {
        let now = Instant::now();
        let mut apps = Apps::default();
        apps.open("a.a", 10_100, now);
        assert!(apps.reconcile(&[], &ids_of(&["a.a"]), now).is_empty());
        assert_eq!(apps.foreground_uid(), None);

        apps.open("a.a", 10_100, now);
        let running = ids_of(&["a.a"]);
        assert_eq!(apps.reconcile(&running, &[], now), running);
        assert_eq!(apps.foreground_uid(), None);
        // Left over from before the manager restarted: nobody knows it, so it goes.
        assert_eq!(apps.reconcile(&running, &running, now), running);
    }
}
