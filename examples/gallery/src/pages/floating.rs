//! A bar that floats, round buttons for what is done here, and the three dots for the rest.

use crate::msg::Msg;
use crate::state::{Ask, Gallery};
use rd_sdk::design::{Icon, Page, Tone};

impl Gallery {
    pub(crate) fn floating_bar(&self) -> Page<Msg> {
        Page::new("Floating bar")
            .key("floating bar")
            .back(Msg::Leave)
            .more(Msg::Dialog(Ask::More))
            .text(format!("Pressed {} times", self.presses))
            .round(Icon::Stop, Msg::Press, Tone::Quiet)
            .round(Icon::Play, Msg::Press, Tone::Usual)
            .nav_symbols(
                self.place,
                [
                    (Icon::Alarm, "Alarm", Msg::Place(0)),
                    (Icon::Globe, "World", Msg::Place(1)),
                    (Icon::Hourglass, "Timer", Msg::Place(2)),
                ],
            )
    }
}
