//! Fields to type into.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::Keys;
use rd_sdk::design::Page;

impl Gallery {
    pub(crate) fn writing(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Input: one line")
            .field(&self.name, "Your name", Msg::Name)
            .secret_field(&self.secret, "A password", Msg::Secret)
            .field(&self.number, "A number", Msg::Number)
            .keyboard(Keys::Number)
            .search(&self.query, Msg::Query)
            .dropdown(
                "Drop-down",
                &["One", "Two", "Three"],
                self.picked,
                self.open,
                Msg::Open,
                Msg::Pick,
            )
            .field(&self.email, "An address", Msg::Email)
            .keyboard(Keys::Email)
            .field(&self.message, "Enter sends it", Msg::Message)
            .keyboard(Keys::Send)
            .submit(Msg::Send)
            .header("Editor: fills what is left")
            .text_area(&self.text, Msg::Text)
    }
}
