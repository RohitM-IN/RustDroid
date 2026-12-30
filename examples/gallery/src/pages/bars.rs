//! Bars above and below, two panes and a page with nothing on it.

use crate::msg::Msg;
use crate::state::{Ask, Gallery};
use rd_sdk::design::{Page, Tone, item};

impl Gallery {
    /// Tabs look at one thing in several ways; the bottom bar moves between places.
    pub(crate) fn places(&self) -> Page<Msg> {
        Page::new("Places")
            .key("places")
            .back(Msg::Leave)
            .action("Add", Msg::Press)
            .tabs(self.way, [("Day", Msg::Way(0)), ("Week", Msg::Way(1))])
            .text(format!("Place {}, way {}", self.place + 1, self.way + 1))
            .nav(
                self.place,
                [
                    ("Inbox", Msg::Place(0)),
                    ("Sent", Msg::Place(1)),
                    ("Bin", Msg::Place(2)),
                ],
            )
            .badge(0, 3)
    }

    pub(crate) fn tools(&self) -> Page<Msg> {
        Page::new("Tools")
            .back(Msg::Leave)
            .danger("Delete", Msg::Dialog(Ask::Reset))
            .text(format!("Pressed {} times", self.presses))
            .tool("Copy", Msg::Press, Tone::Quiet)
            .tool("Share", Msg::Press, Tone::Usual)
    }

    pub(crate) fn two_panes(&self) -> Page<Msg> {
        let back = if self.detail {
            Msg::Detail(false)
        } else {
            Msg::Leave
        };
        Page::new("Panes").back(back).panes(
            self.detail,
            |list| list.item(item("Open the detail").tap(Msg::Detail(true))),
            |detail| detail.text("The detail, beside the list where there is room."),
        )
    }

    pub(crate) fn empty() -> Page<Msg> {
        Page::new("Empty")
            .back(Msg::Leave)
            .empty("Nothing here yet", "What is added shows on this page.")
    }
}
