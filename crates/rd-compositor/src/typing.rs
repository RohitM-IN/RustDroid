//! The on-screen keyboard: when it is up, and where what it types goes. Also the clipboard,
//! which only what is on screen and in use may touch.

use crate::{Manager, Owner};
use rd_interfaces::window::{CLIPBOARD, Event, Keys, Typed};
use rd_ipc_core::CallError;

impl Manager {
    fn seen(&self, uid: u32) -> bool {
        // The home screen is not seen while an application covers it.
        self.shown(uid) && !(Some(uid) == self.home && self.foreground.is_some())
    }

    /// Whether the caller has the surface being typed into or pressed last, and no lock screen
    /// covers it.
    fn in_use(&self, owner: Owner) -> bool {
        let locked = self.surfaces.iter().any(|s| Some(s.owner.uid) == self.lock);
        let used = [self.typed_into(), self.focus];
        !locked
            && self
                .surfaces
                .iter()
                .any(|s| s.owner == owner && self.seen(s.owner.uid) && used.contains(&Some(s.id)))
    }

    pub fn copy(&mut self, owner: Owner, text: &str) -> Result<(), CallError> {
        if !self.in_use(owner) {
            return Err(CallError::PermissionDenied);
        }
        // Copying nothing loses nothing.
        if !text.is_empty() {
            self.clipboard = text.chars().take(CLIPBOARD).collect();
        }
        Ok(())
    }

    pub fn paste(&self, owner: Owner) -> Result<Option<String>, CallError> {
        if !self.in_use(owner) {
            return Err(CallError::PermissionDenied);
        }
        Ok(Some(self.clipboard.clone()).filter(|text| !text.is_empty()))
    }

    /// The surface typed into: the topmost on screen of those that asked.
    pub(crate) fn typed_into(&self) -> Option<u32> {
        self.surfaces
            .iter()
            .rev()
            .find(|s| self.wanting.contains_key(&s.id) && self.seen(s.owner.uid))
            .map(|s| s.id)
    }

    /// `keys` is what to show, or `None` to let the keyboard go.
    pub fn typing(&mut self, owner: Owner, id: u32, keys: Option<Keys>) -> Result<(), CallError> {
        self.owned(owner, id)?;
        match keys {
            Some(keys) => self.wanting.insert(id, keys),
            None => self.wanting.remove(&id),
        };
        self.update_keyboard();
        Ok(())
    }

    /// Passes on a key of the on-screen keyboard.
    pub fn type_key(&mut self, owner: Owner, typed: Typed) -> Result<(), CallError> {
        if Some(owner.uid) != self.keyboard {
            return Err(CallError::PermissionDenied);
        }
        if let Some(surface) = self.typed_into() {
            self.send(surface, Event::Typed { surface, typed });
        }
        Ok(())
    }

    /// Brings the keyboard up or takes it away, changes what it shows, and tells it. `true` if
    /// it did any of these.
    pub(crate) fn update_keyboard(&mut self) -> bool {
        let into = self.typed_into();
        let up = into.is_some();
        let shown = into.and_then(|id| self.wanting.get(&id).copied());
        let shown = shown.unwrap_or_default();
        let came = up != self.keyboard_up;
        // It comes up showing text, so is told of anything else.
        let changed = up && shown != if came { Keys::Text } else { self.keyboard_keys };
        if !came && !changed {
            return false;
        }
        (self.keyboard_up, self.keyboard_keys) = (up, shown);
        let boards: Vec<_> = self
            .surfaces
            .iter()
            .filter(|s| Some(s.owner.uid) == self.keyboard)
            .map(|s| (s.id, s.at))
            .collect();
        for (surface, at) in boards {
            self.damage.push(at);
            if came {
                if !up {
                    self.grab = self.grab.filter(|&g| g != surface);
                }
                let visible = up;
                self.send(surface, Event::Visible { surface, visible });
            }
            if changed {
                let keys = shown;
                self.send(surface, Event::Layout { surface, keys });
            }
        }
        true
    }
}
