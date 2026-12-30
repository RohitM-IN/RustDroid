//! A box that has the keyboard at once, and a page that takes the keys itself.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::Typed;
use rd_sdk::design::{Page, type_at};

impl Gallery {
    /// The box a page is opened for takes what is typed without being tapped first.
    pub(crate) fn ready(&self) -> Page<Msg> {
        Page::new("Ready to type")
            .back(Msg::Leave)
            .text("The second box has the keyboard.")
            .field(&self.email, "An address", Msg::Email)
            .field(&self.name, "Your name", Msg::Name)
            .focus()
    }

    /// The keyboard types into the page itself, which keeps the text and where it is.
    pub(crate) fn keys(&self) -> Page<Msg> {
        Page::new("Keys")
            .back(Msg::Leave)
            .typing(true, Msg::Key)
            .text(format!("{}|", self.raw))
    }

    pub(crate) fn typed(&mut self, key: Typed) {
        if let Some((text, _)) = type_at(&self.raw, self.raw.len(), key, true) {
            self.raw = text;
        }
    }
}
