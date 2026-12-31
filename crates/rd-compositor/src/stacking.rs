//! Which surfaces are shown, and what is above what.

use crate::Manager;
use rd_interfaces::ids;
use rd_interfaces::window::Event;

impl Manager {
    pub(crate) fn shown(&self, uid: u32) -> bool {
        if Some(uid) == self.keyboard {
            return self.keyboard_up;
        }
        let application = uid >= ids::FIRST_APP || ids::SYSTEM_APPS.contains(&uid);
        !self.managed || !application || self.foreground == Some(uid)
    }

    /// Home at the bottom, then others, the foreground application, the keyboard, the dialog and picker,
    /// the bar and the lock screen.
    pub(crate) fn restack(&mut self) {
        let (home, bar, dialog, foreground) = (self.home, self.bar, self.dialog, self.foreground);
        let (lock, keyboard, picker) = (self.lock, self.keyboard, self.picker);
        self.surfaces.sort_by_key(|s| match Some(s.owner.uid) {
            uid if uid == home => 0,
            uid if uid == lock => 6,
            uid if uid == bar => 5,
            uid if uid == dialog || uid == picker => 4,
            uid if uid == keyboard => 3,
            uid if uid == foreground => 2,
            _ => 1,
        });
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
        self.foreground = uid;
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
