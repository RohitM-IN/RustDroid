//! A calendar and a choice of the time of day.

use crate::design::steps::{self, Date};
use crate::design::{Align, Cell, Height, Justify, Page, TextStyle, Tone};

impl<M> Page<M> {
    /// A month to choose a day from, `chosen` marked. `shown` says which month, whatever its
    /// day; `turn` is given another to show, and `pick` the day tapped.
    pub fn calendar(
        self,
        chosen: Date,
        shown: Date,
        turn: impl Fn(Date) -> M,
        pick: impl Fn(Date) -> M,
    ) -> Self {
        self.calendar_from(false, chosen, shown, turn, pick)
    }

    /// As [`Page::calendar`], with each week beginning on Sunday if `sunday`, else Monday.
    pub fn calendar_from(
        self,
        sunday: bool,
        chosen: Date,
        shown: Date,
        turn: impl Fn(Date) -> M,
        pick: impl Fn(Date) -> M,
    ) -> Self {
        let month = shown.month.clamp(1, 12);
        let of = |year, month, day| Date { year, month, day };
        let before = if month == 1 {
            of(shown.year.saturating_sub(1), 12, 1)
        } else {
            of(shown.year, month - 1, 1)
        };
        let after = if month == 12 {
            of(shown.year + 1, 1, 1)
        } else {
            of(shown.year, month + 1, 1)
        };
        let name = format!("{} {}", self.words.months[month as usize - 1], shown.year);
        let (empty, days) = steps::month(shown.year, month);
        let mut week = self.words.week;
        let mut empty = empty;
        if sunday {
            week.rotate_right(1);
            empty = (empty + 1) % 7;
        }
        let mut cells: Vec<Cell<M>> = week.iter().map(|day| Cell::word(*day)).collect();
        cells.extend((0..empty).map(|_| Cell::blank()));
        cells.extend((1..=days).map(|day| {
            let date = of(shown.year, month, day);
            let tone = if date == chosen {
                Tone::Usual
            } else {
                Tone::Quiet
            };
            Cell::button(day.to_string(), pick(date), tone)
        }));
        let rows = (cells.len() as u32).div_ceil(7);
        self.row(|row| {
            row.button("<", turn(before), Tone::Quiet)
                .weight(0)
                .label(name, TextStyle::Subtitle)
                .weight(0)
                .margin(0)
                .button(">", turn(after), Tone::Quiet)
                .weight(0)
        })
        .align(Align::Middle)
        .justify(Justify::Between)
        .grid(7, Height::Units(rows * 44), cells)
    }

    /// The hours of a day, and the minutes in fives, to choose a time from. `minutes` count
    /// from midnight, and `set` is given what a choice makes of them.
    pub fn clock(self, minutes: u32, set: impl Fn(u32) -> M) -> Self {
        let (hour, minute) = (minutes / 60 % 24, minutes % 60);
        let cell = |text: String, on: bool, to: u32| {
            let tone = if on { Tone::Usual } else { Tone::Quiet };
            Cell::button(text, set(to), tone)
        };
        let hours = (0..24)
            .map(|h| cell(format!("{h:02}"), h == hour, h * 60 + minute))
            .collect();
        let fives = (0..60)
            .step_by(5)
            .map(|m| cell(format!(":{m:02}"), m == minute, hour * 60 + m))
            .collect();
        let words = self.words;
        self.header(words.hour)
            .grid(6, Height::Units(176), hours)
            .header(words.minute)
            .grid(6, Height::Units(88), fives)
    }
}
