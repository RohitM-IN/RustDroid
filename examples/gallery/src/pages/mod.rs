//! What takes the whole page, left with the back button.

mod bars;
mod floating;
mod form;
mod french;
mod typing;
mod viewer;

use crate::msg::Msg;
use crate::state::{Gallery, Screen};
use rd_sdk::design::Page;

impl Gallery {
    pub(crate) fn whole_page(&self, screen: Screen) -> Page<Msg> {
        match screen {
            Screen::Places => self.places(),
            Screen::Floating => self.floating_bar(),
            Screen::Form => self.form(),
            Screen::Tools => self.tools(),
            Screen::Panes => self.two_panes(),
            Screen::Empty => Self::empty(),
            Screen::Keys => self.keys(),
            Screen::French => self.french(),
            Screen::Viewer => self.viewer(),
            Screen::Ready => self.ready(),
        }
    }
}
