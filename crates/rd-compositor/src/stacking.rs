//! Which surfaces are shown, and what is above what.

use crate::Manager;
use rd_interfaces::ids;
use rd_interfaces::window::Event;

/// Whether windows of this user are an application's, shown only while it is on screen.
pub(crate) fn application(uid: u32) -> bool {
    uid >= ids::FIRST_APP || ids::SYSTEM_APPS.contains(&uid)
}

impl Manager {
    pub(crate) fn shown(&self, uid: u32) -> bool {
        if Some(uid) == self.keyboard {
            return self.keyboard_up;
        }
        !self.managed || !application(uid) || self.foreground == Some(uid)
    }

    /// Home at the bottom, then others, the foreground application, the keyboard, the dialog and picker,
    /// the bar, the lock screen and what is let over it.
    pub(crate) fn restack(&mut self) {
        let (home, bar, dialog, foreground) = (self.home, self.bar, self.dialog, self.foreground);
        let (lock, keyboard, picker) = (self.lock, self.keyboard, self.picker);
        let over = self.over_lock;
        self.surfaces.sort_by_key(|s| match Some(s.owner.uid) {
            uid if uid == home => 0,
            uid if uid == over && over.is_some() => 7,
            uid if uid == lock => 6,
            uid if uid == bar => 5,
            uid if uid == dialog || uid == picker => 4,
            uid if uid == keyboard => 3,
            uid if uid == foreground => 2,
            _ => 1,
        });
    }

    /// The user let over the lock screen, while both have something to show. Nothing else is
    /// then touched.
    pub(crate) fn raised(&self) -> Option<u32> {
        let (_, _, locked) = self.drawn();
        self.over_lock.filter(|&uid| {
            let mut surfaces = self.surfaces.iter();
            locked && surfaces.any(|s| s.owner.uid == uid && s.pixels.is_some())
        })
    }

    /// Lets the application on screen, `uid`, lie over the lock screen, or ends that. Returns
    /// whether the screen changed.
    pub fn set_over_lock(&mut self, uid: Option<u32>) -> bool {
        if uid.is_some() && uid != self.foreground || uid == self.over_lock {
            return false;
        }
        self.over_lock = uid;
        // A finger down on what was there does not carry over to what is there now.
        (self.grab, self.edge) = (None, None);
        self.restack();
        self.damage.extend(self.surfaces.iter().map(|s| s.at));
        true
    }

    /// Whether the home screen, the bar and the lock screen have pictures to show.
    pub fn drawn(&self) -> (bool, bool, bool) {
        let drawn = |user: Option<u32>| {
            self.surfaces
                .iter()
                .any(|s| Some(s.owner.uid) == user && s.pixels.is_some())
        };
        (drawn(self.home), drawn(self.bar), drawn(self.lock))
    }

    /// Tells every window that the theme changed.
    pub fn restyle(&mut self) {
        let all: Vec<_> = self.surfaces.iter().map(|s| s.id).collect();
        for surface in all {
            self.send(surface, Event::Restyle { surface });
        }
    }

    /// Returns whether the screen changed.
    pub fn set_foreground(&mut self, uid: Option<u32>) -> bool {
        if self.foreground == uid {
            return false;
        }
        let before: Vec<_> = self
            .surfaces
            .iter()
            .map(|s| (s.id, self.shown(s.owner.uid)))
            .collect();
        let was_covered = self.foreground.is_some();
        // Pressed on the home screen just before, it was opened from there.
        if let Some(uid) = uid {
            match self.pressed_home.take() {
                Some(at) => self.origins.insert(uid, at),
                None => self.origins.remove(&uid),
            };
        }
        self.foreground = uid;
        // What was let over the lock screen stays only while it is on screen.
        self.over_lock = self.over_lock.filter(|&over| self.foreground == Some(over));
        let changed: Vec<_> = before
            .into_iter()
            .filter_map(|(id, was)| {
                let s = self.surfaces.iter().find(|s| s.id == id)?;
                let visible = self.shown(s.owner.uid);
                (visible != was).then_some((id, visible, s.at))
            })
            .collect();
        for &(surface, visible, at) in &changed {
            self.damage.push(at);
            if !visible {
                self.focus = self.focus.filter(|&f| f != surface);
                self.grab = self.grab.filter(|&g| g != surface);
            }
            self.send(surface, Event::Visible { surface, visible });
            self.transition(surface, !visible);
        }
        // Where a finger had it has been taken up by the transition.
        self.lift = 0;
        self.restack();
        // The home screen is told when applications cover it and when they leave.
        let covered = self.foreground.is_some();
        if covered != was_covered {
            let home: Vec<_> = self
                .surfaces
                .iter()
                .filter(|s| Some(s.owner.uid) == self.home)
                .map(|s| s.id)
                .collect();
            for surface in home {
                let visible = !covered;
                self.send(surface, Event::Visible { surface, visible });
            }
        }
        let keys = self.update_keyboard();
        keys || !changed.is_empty()
    }
}
