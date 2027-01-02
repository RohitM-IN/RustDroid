//! The dialogs, which lie over whichever page is showing.

use crate::msg::Msg;
use crate::state::{Ask, Gallery, SIZES};
use rd_sdk::design::{Dialog, Tone, dialog, menu, popup};

impl Gallery {
    pub(crate) fn asked(&self) -> Option<Dialog<Msg>> {
        let cancel = ("Cancel", Msg::Cancel);
        Some(match self.asking? {
            // A question is for what cannot be undone.
            Ask::Reset => dialog(
                "Reset the gallery?",
                "Everything typed is lost.",
                cancel,
                ("Reset", Msg::Reset, Tone::Danger),
            ),
            Ask::More => popup(Msg::Cancel)
                .choice("Edit", Msg::Cancel, Tone::Quiet)
                .choice("Settings", Msg::Cancel, Tone::Quiet),
            Ask::Opened => {
                menu("Opened", cancel).text(format!("{}, {} bytes", self.got.0, self.got.1))
            }
            Ask::Size => {
                let mut list = popup(Msg::Cancel).under("Size");
                for (at, name) in SIZES.into_iter().enumerate() {
                    let tone = if at == self.picked {
                        Tone::Usual
                    } else {
                        Tone::Quiet
                    };
                    list = list.choice(name, Msg::Pick(at), tone);
                }
                list
            }
            Ask::Menu => menu("Choose one", cancel)
                .choice("This", Msg::Cancel, Tone::Usual)
                .choice("That", Msg::Cancel, Tone::Usual),
            Ask::Name => menu("Your name", cancel)
                .field(&self.name, "Name", Msg::Name)
                .submit(Msg::Cancel)
                .choice("Keep", Msg::Cancel, Tone::Usual),
            Ask::Job => menu("Copying", cancel)
                .text("Tapping outside leaves it to go on.")
                .progress((self.presses * 100 + 300).min(1000))
                .dismiss(Msg::Cancel),
        })
    }
}
