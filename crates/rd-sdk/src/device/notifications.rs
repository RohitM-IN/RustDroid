//! Telling the user something, though this application is not on screen.

use crate::Device;
use rd_interfaces::notifications::{self, Cancel, Post, PostWith, TakeActions};
use rd_service::{Error, connect};

fn call<M: rd_ipc_core::Method>(args: &M::Args) -> Result<M::Reply, Error> {
    Ok(connect(notifications::NAME)?.invoke::<M>(args)?)
}

impl Device {
    /// Shows a notification, replacing the one with this `id`. An application may have 8.
    /// `false` if it is not shown, as when the user has turned this application's off.
    pub fn notify(&mut self, id: u32, title: &str, text: &str) -> bool {
        call::<Post>(&(id, title.to_owned(), text.to_owned())).is_ok()
    }

    /// As [`Device::notify`], with buttons, at most 3. Pressing one takes the notification
    /// away and opens the application, which learns of it from [`Device::pressed_actions`].
    pub fn notify_with(&mut self, id: u32, title: &str, text: &str, actions: &[&str]) -> bool {
        let actions = actions.iter().map(|&a| a.to_owned()).collect();
        call::<PostWith>(&(id, title.to_owned(), text.to_owned(), actions)).is_ok()
    }

    /// The buttons pressed since this was last asked: the notification's ID, and which by its
    /// place. Ask when the application comes on screen.
    pub fn pressed_actions(&mut self) -> Vec<(u32, usize)> {
        let pressed = call::<TakeActions>(&()).unwrap_or_default();
        pressed
            .into_iter()
            .map(|(id, at)| (id, usize::from(at)))
            .collect()
    }

    /// Takes one back. `false` if the system could not be asked.
    pub fn cancel_notification(&mut self, id: u32) -> bool {
        call::<Cancel>(&id).is_ok()
    }
}
