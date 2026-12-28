//! The on-screen keyboard: when it is up, and where what it types goes.

use crate::{Manager, Owner};
use rd_interfaces::window::{Event, Typed};
use rd_ipc_core::CallError;

impl Manager {
    /// The surface typed into: the topmost on screen of those that asked.
    pub(crate) fn typed_into(&self) -> Option<u32> {
        let seen = |uid| {
            // The home screen is not seen while an application covers it.
            self.shown(uid) && !(Some(uid) == self.home && self.foreground.is_some())
        };
        self.surfaces
            .iter()
            .rev()
            .find(|s| self.wanting.contains(&s.id) && seen(s.owner.uid))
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
