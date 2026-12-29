//! Passing text to other applications: the clipboard and sharing.

use super::Device;
use rd_interfaces::apps;
use rd_service::connect;

impl Device {
    /// Puts text on the clipboard, as when the user asks for something to be copied. Only
    /// works while this application is the one in use.
    pub fn copy(&mut self, text: &str) -> bool {
        use rd_interfaces::window;
        let copied =
            connect(window::NAME).and_then(|mut w| Ok(w.invoke::<window::Copy>(&text.to_owned())?));
        copied.is_ok()
    }

    /// Offers text to other applications: the user chooses which, if any.
    pub fn share(&mut self, text: &str) {
        crate::share::ask(crate::share::Handed::Text(text.into()));
    }

    /// The text another application just shared with this one, given once.
    pub fn received_text(&mut self) -> Option<String> {
        connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::TakeText>(&())?))
            .ok()?
    }
}
