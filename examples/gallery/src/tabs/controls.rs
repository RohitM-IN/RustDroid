//! Controls change one thing. Name what a button does, not "OK".

use crate::msg::Msg;
use crate::state::{Ask, Gallery, Tab};
use rd_sdk::design::{Align, Height, Justify, Page, TextStyle, Tone, item};

impl Gallery {
    pub(crate) fn controls(&self, page: Page<Msg>) -> Page<Msg> {
        let page = self.choices(page);
        let page = self.buttons(page);
        let page = self.filter_chips(page);
        let page = self.rows_and_cards(page);
        let page = self.own_parts(page);
        let page = self.arrangement(page);
        self.held_and_crumbs(page)
    }

    /// Switch, check and radio button.
    fn choices(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Switch: takes effect at once")
            .item(item("Airplane mode").switch(self.switched, Msg::Switch))
            .header("Check: one of several choices")
            .item(item("Include pictures").check(self.checked, Msg::Check))
            .header("Radio: the one chosen of several")
            .item(item("Automatic").radio(!self.checked, Msg::Check))
    }

    /// Buttons, and parts that cannot be used now.
    fn buttons(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Buttons: one main action to a page")
            .button(format!("Pressed {}", self.presses), Msg::Press, Tone::Usual)
            .button("Beside the main choice", Msg::Press, Tone::Quiet)
            .button("Reset", Msg::Ask, Tone::Danger)
            .button("Cannot be used now", Msg::Press, Tone::Usual)
            .enabled(false)
            .item(
                item("Neither can this")
                    .switch(true, Msg::Press)
                    .enabled(false),
            )
    }

    /// Any number of a few.
    fn filter_chips(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Chips: any number of a few").chips(
            ["Photos", "Music", "Documents", "Downloads"]
                .iter()
                .enumerate()
                .map(|(at, name)| (name.to_string(), self.chips[at], Msg::Chip(at))),
        )
    }

    /// Parts side by side, and how they share the room.
    fn rows_and_cards(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Row and card: parts side by side")
            .card(|card| {
                card.text("A card holds what belongs together.").row(|row| {
                    row.button("No", Msg::Press, Tone::Quiet)
                        .button("Yes", Msg::Press, Tone::Usual)
                })
            })
            .header("Weight, justify and align")
            .row(|row| {
                row.field(&self.name, "A wide box", Msg::Name)
                    .weight(3)
                    .button("Go", Msg::Press, Tone::Usual)
            })
            .row(|row| {
                row.button("Cancel", Msg::Press, Tone::Quiet)
                    .weight(0)
                    .button("Save", Msg::Press, Tone::Usual)
                    .weight(0)
            })
            .justify(Justify::End)
            .align(Align::Middle)
    }

    /// Text, a card to tap and a box that scrolls.
    fn own_parts(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Your own: text, a card to tap and a box that scrolls")
            .card(|card| {
                card.label("Tap this card", TextStyle::Heading)
                    .note("Its parts need not answer.")
            })
            .tap(Msg::Press)
            .scroll(160, |within| {
                within.items((1..=8).map(|n| item(format!("Inside {n}")).tap(Msg::Press)))
            })
    }

    /// Columns, spacing and where parts sit.
    fn arrangement(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Column, spacing and margin")
            .row(|row| {
                row.column(|column| {
                    column.button("Above", Msg::Press, Tone::Quiet).button(
                        "Below",
                        Msg::Press,
                        Tone::Quiet,
                    )
                })
                .button("Beside", Msg::Press, Tone::Usual)
            })
            .spacing(24)
            .margin(24)
            .header("Spread apart, at the start and at the end")
            .row(|row| {
                row.button("First", Msg::Press, Tone::Quiet)
                    .weight(0)
                    .button("Last", Msg::Press, Tone::Quiet)
                    .weight(0)
            })
            .justify(Justify::Between)
            .row(|row| {
                row.button("Middle", Msg::Press, Tone::Quiet)
                    .weight(0)
                    .label("at the start", TextStyle::Detail)
                    .weight(0)
            })
            .justify(Justify::Middle)
            .align(Align::Start)
            .row(|row| {
                row.button("End", Msg::Press, Tone::Quiet)
                    .label("of the row", TextStyle::Detail)
            })
            .align(Align::End)
    }

    /// Holding, tips, crumbs and progress.
    fn held_and_crumbs(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Hold a group, or rest on a part for its tip")
            .card(|card| card.text("Hold this card."))
            .hold(Msg::Dialog(Ask::Menu))
            .button("Rest a finger here", Msg::Press, Tone::Quiet)
            .tip("A tip says what a part does")
            .header("Crumbs: the way to here")
            .crumbs([
                ("Home".to_string(), Msg::Show(Tab::Controls)),
                ("Lists".to_string(), Msg::Show(Tab::Lists)),
                ("Here".to_string(), Msg::Press),
            ])
            .gap()
            .space(Height::Units(16))
            .divider()
            .header("Progress")
            .progress((self.presses * 100).min(1000))
    }
}
