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
        let before = self.place_shown();
        self.apply(message);
        let now = self.place_shown();
        // Said for the boot test to follow.
        if now != before {
            println!("[GALLERY] {now}");
        }
    }
}

impl Gallery {
    /// Where the user is: the place, and whatever is over it.
    fn place_shown(&self) -> String {
        let mut shown = match self.screen {
            Some(screen) => format!("{screen:?}"),
            None => format!("{:?}", self.tab),
        };
        if let Some(asking) = self.asking {
            shown = format!("{shown}, asking {asking:?}");
        }
        if self.sheet {
            shown.push_str(", sheet");
        }
        shown
    }
}

fn main() {
    println!("[GALLERY] opened");
    run(Gallery::default())
}
