//! The design system, shown. Nothing here has a coordinate or a size.
//!
//! - `state` is what is remembered, `msg` what can be asked and `update` what that changes.
//! - `tabs/` has a file for each place of the drawer.
//! - `pages/` has what takes the whole page, and `dialogs` what lies over it.

mod dialogs;
mod msg;
mod pages;
mod photo;
mod state;
mod tabs;
mod update;

use msg::Msg;
use rd_sdk::Device;
use rd_sdk::design::{App, Page, run};
use state::Gallery;

impl App for Gallery {
    type Msg = Msg;

    fn page(&self) -> Page<Msg> {
        let page = match self.screen {
            Some(screen) => self.whole_page(screen),
            None => self.tabbed_page(),
        };
        page.dialog(self.asked())
    }

    fn update(&mut self, message: Msg, _device: &mut Device) {
        self.apply(message);
    }
}

fn main() {
    run(Gallery::default())
}
