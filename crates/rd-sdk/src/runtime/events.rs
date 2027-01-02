//! What the window tells the application: each event, and what it does about it.

use super::{Session, chosen_theme, go_home, keep_state};
use crate::App;
use rd_interfaces::window::Event;
use rd_ui::keyboard::{self, Typed};

impl<A: App> Session<'_, A> {
    /// Acts on an event. `true` if the picture changed in a way the application cannot show.
    pub(super) fn handle(&mut self, event: Event) -> bool {
        if let Some(changed) = self.handle_sharing(&event) {
            return changed;
        }
        match event {
            Event::Visible { visible, .. } => {
                self.visible = visible;
                self.app.visibility(visible, &mut self.device);
                if !visible {
                    keep_state(self.app.save().unwrap_or_default());
                }
                // It may have been changed while away.
                if visible {
                    self.look = chosen_theme();
                    return true;
                }
            }
            Event::Restyle { .. } => self.look = chosen_theme(),
            Event::Back { .. } => {
                if !self.app.back() {
                    go_home();
                }
            }
            Event::Button {
                x,
                y,
                pressed: true,
                ..
            } => {
                self.first = (x, y);
                return self.landed(x, y);
            }
            Event::Motion { x, y, .. } => {
                if let Some(second) = self.second.filter(|s| s.pinching) {
                    self.pinched((x, y), second.at);
                    self.first = (x, y);
                } else {
                    self.first = (x, y);
                    self.moved(x, y);
                }
            }
            Event::Finger {
                finger,
                x,
                y,
                phase,
                ..
            } => return self.other(finger, (x, y), phase),
            Event::Button {
                x,
                y,
                pressed: false,
                ..
            } => return self.lifted(x, y),
            Event::Typed { typed, .. } => self.typed(typed),
            _ => {}
        }
        false
    }

    /// While "Share with" is up, the application is not touched or typed into. `None` for an
    /// event that is still the application's.
    fn handle_sharing(&mut self, event: &Event) -> Option<bool> {
        let sheet = self.sharing.as_mut()?;
        match *event {
            Event::Button {
                x,
                y,
                pressed: false,
                ..
            } => {
                if sheet.tap(x, y) {
                    self.sharing = None;
                }
                return Some(true);
            }
            Event::Back { .. } => {
                self.sharing = None;
                return Some(true);
            }
            Event::Visible { visible: false, .. } => self.sharing = None,
            Event::Button { .. }
            | Event::Motion { .. }
            | Event::Finger { .. }
            | Event::Typed { .. }
            | Event::Key { .. } => return Some(false),
            _ => {}
        }
        None
    }

    /// A key of the keyboard. The clipboard's two are seen to here.
    fn typed(&mut self, typed: Typed) {
        match typed {
            Typed::Cut => {
                if let Some(text) = self.app.copy()
                    && self.window.copy(&text)
                {
                    self.app.typed(typed, &mut self.device);
                }
            }
            Typed::Copy => {
                if let Some(text) = self.app.copy() {
                    self.window.copy(&text);
                }
            }
            Typed::Paste => {
                let text = self.window.paste().unwrap_or_default();
                for typed in keyboard::pasted(&text, self.app.multiline()) {
                    self.app.typed(typed, &mut self.device);
                }
            }
            typed => self.app.typed(typed, &mut self.device),
        }
    }
}
