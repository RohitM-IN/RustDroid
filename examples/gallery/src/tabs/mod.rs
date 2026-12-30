//! The places of the drawer.

mod controls;
mod lists;
mod long;
mod parts;
mod pictures;
mod screens;
mod writing;

use crate::msg::Msg;
use crate::state::{Gallery, Tab};
use rd_sdk::design::{Page, TextStyle, Tone};

impl Gallery {
    /// The page of the chosen place, with what every place has: the drawer, pulling to
    /// refresh and the sheet.
    pub(crate) fn tabbed_page(&self) -> Page<Msg> {
        let tabs = [
            ("Controls", Msg::Show(Tab::Controls)),
            ("Lists", Msg::Show(Tab::Lists)),
            ("Writing", Msg::Show(Tab::Writing)),
            ("Parts", Msg::Show(Tab::Parts)),
            ("Pictures", Msg::Show(Tab::Pictures)),
            ("Screens", Msg::Show(Tab::Screens)),
            ("Long", Msg::Show(Tab::Long)),
        ];
        let page = Page::new("Gallery").drawer(self.tab as usize, tabs);
        let page = match self.tab {
            Tab::Controls => self.controls(page),
            Tab::Lists => self.lists(page),
            Tab::Writing => self.writing(page),
            Tab::Parts => self.parts(page),
            Tab::Pictures => self.pictures(page),
            Tab::Screens => self.screens(page),
            Tab::Long => Self::long(page),
        };
        let page = page.refresh(self.refreshing, Msg::Refresh);
        let page = if self.refreshing {
            page.snackbar("Pulled to refresh", "Done", Msg::Refreshed)
        } else {
            page
        };
        self.with_sheet(page)
    }

    fn with_sheet(&self, page: Page<Msg>) -> Page<Msg> {
        if !self.sheet {
            return page;
        }
        page.sheet(Msg::Sheet(false), |sheet| {
            sheet
                .label("A sheet", TextStyle::Subtitle)
                .text("It holds any parts. Tap outside it to put it away.")
                .button("Done", Msg::Sheet(false), Tone::Usual)
        })
    }
}
