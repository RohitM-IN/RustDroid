//! The on-screen keyboard: when it is up, and where what it types goes. Also the clipboard,
//! which only what is on screen and in use may touch.

use crate::{Manager, Owner};
use rd_interfaces::window::{CLIPBOARD, Event, Typed};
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
            .find(|s| self.wanting.contains(&s.id) && self.seen(s.owner.uid))
            .map(|s| s.id)
    }

    pub fn typing(&mut self, owner: Owner, id: u32, on: bool) -> Result<(), CallError> {
        self.owned(owner, id)?;
        if on {
            self.wanting.insert(id);
        } else {
            self.wanting.remove(&id);
        }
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

    /// Brings the keyboard up or takes it away, and tells it. `true` if it did either.
    pub(crate) fn update_keyboard(&mut self) -> bool {
        let up = self.typed_into().is_some();
        if up == self.keyboard_up {
            return false;
        }
        self.keyboard_up = up;
        let keys: Vec<_> = self
            .surfaces
            .iter()
            .filter(|s| Some(s.owner.uid) == self.keyboard)
            .map(|s| (s.id, s.at))
            .collect();
        for (surface, at) in keys {
            self.damage.push(at);
            if !up {
                self.grab = self.grab.filter(|&g| g != surface);
            }
            let visible = up;
            self.send(surface, Event::Visible { surface, visible });
        }
        true
    }
}
