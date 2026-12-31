//! Lists are many of the same thing.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::design::{AppIcon, Art, Glyph, Page, item};

impl Gallery {
    pub(crate) fn lists(&self, page: Page<Msg>) -> Page<Msg> {
        let page = self.swiped_and_held(page);
        let page = self.kinds_of_art(page);
        let page = self.marks(page);
        self.rows_to_scroll(page)
    }

    /// A row swiped away can be had back.
    fn swiped_and_held(&self, page: Page<Msg>) -> Page<Msg> {
        let kept = (1..=3).filter(|n| self.gone & (1 << n) == 0);
        let page = match self.last {
            Some(n) => page.snackbar(format!("Removed {n}"), "Undo", Msg::Undo),
            None => page,
        };
        page.floating("Add", Msg::Press)
            .section(
                "Swipe one away",
                kept.map(|n| item(format!("Message {n}")).dismiss(Msg::Away(n))),
            )
            .section(
                "Items",
                [
                    item("A title only").tap(Msg::Press),
                    item("With detail")
                        .detail("A second, quieter line")
                        .tap(Msg::Press),
                    item("Hold me")
                        .detail("For what is done less often")
                        .hold(Msg::Ask),
                ],
            )
    }

    /// What can stand at the start of a row.
    fn kinds_of_art(&self, page: Page<Msg>) -> Page<Msg> {
        page.section(
            "Art",
            [
                ("Symbol", Art::Symbol(Glyph::Settings, 0x6D_5BD0)),
                (
                    "Application",
                    Art::App(AppIcon {
                        name: None,
                        own: None,
                        glyph: None,
                        colour: 0x2F_7DD1,
                    }),
                ),
                ("Tag", Art::Tag("PDF".into(), 0xE5_484D)),
                ("Folder", Art::Folder(0x17_9C8B)),
                ("Picture", Art::Image(self.photo.0.clone())),
            ]
            .map(|(name, art)| item(name).art(art).tap(Msg::Press)),
        )
    }

    /// Rows chosen among others, and how much of something is used.
    fn marks(&self, page: Page<Msg>) -> Page<Msg> {
        page.section(
            "Chosen among others",
            [0, 1].map(|n| {
                item(format!("Choice {}", n + 1))
                    .selected(self.picks[n])
                    .tap(Msg::Select(n))
            }),
        )
        .section(
            "How much is used",
            [item("Storage").detail("6 of 10 GB").progress(600)],
        )
    }

    /// Enough rows that the page scrolls.
    fn rows_to_scroll(&self, page: Page<Msg>) -> Page<Msg> {
        page.section(
            "Enough to scroll",
            (1..=12).map(|n| item(format!("Row {n}"))),
        )
    }
}
