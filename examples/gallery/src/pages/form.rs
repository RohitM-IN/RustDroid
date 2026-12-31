//! A form that lies over the page before: closed by its cross, finished by its tick.

use crate::msg::Msg;
use crate::state::{Ask, Gallery, SIZES};
use rd_sdk::design::{Page, item};

impl Gallery {
    pub(crate) fn form(&self) -> Page<Msg> {
        Page::new("A form")
            .key("form")
            .close(Msg::Leave)
            .confirm(Msg::Leave)
            .field(&self.name, "Your name", Msg::Name)
            .header("A row's value, and choices that drop from it")
            .card(|card| {
                card.item(
                    item("Size")
                        .value(SIZES[self.picked])
                        .tap(Msg::Dialog(Ask::Size)),
                )
                .divider()
                .item(item("Version").value("1.0"))
            })
    }
}
