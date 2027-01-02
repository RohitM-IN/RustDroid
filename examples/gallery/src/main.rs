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

    fn tick(&mut self, device: &mut Device) {
        self.take_opened(device);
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
    /// Takes the file another application opened the gallery on, if there is one.
    fn take_opened(&mut self, device: &mut Device) {
        let Some(path) = device.opened() else {
            return;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        println!("[GALLERY] got {name}, {bytes} bytes");
        (self.got, self.asking) = ((name.into_owned(), bytes), Some(state::Ask::Opened));
    }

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
