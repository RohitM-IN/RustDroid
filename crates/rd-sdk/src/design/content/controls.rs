//! What a finger or the keyboard changes.

use crate::design::block::Chip;
use crate::design::steps::{self, Date};
use crate::design::{Align, Block, Page, TextStyle, Tone, Typing};
use crate::{Keys, Typed};

impl<M> Page<M> {
    pub fn button(self, label: impl Into<String>, message: M, tone: Tone) -> Self {
        self.block(Block::Button {
            label: label.into(),
            message,
            tone,
        })
    }

    /// Choices that may each be on or off: the label, whether it is on and what tapping gives.
    pub fn chips(self, chips: impl IntoIterator<Item = (String, bool, M)>) -> Self {
        let chips = chips
            .into_iter()
            .map(|(label, on, message)| Chip { label, on, message });
        self.block(Block::Chips(chips.collect()))
    }

    /// A value out of 1000 that a finger sets.
    pub fn slider(self, done: u32, changed: fn(u32) -> M) -> Self {
        self.block(Block::Slider { done, changed })
    }

    /// One of a few ways, side by side.
    pub fn segmented<const N: usize>(self, chosen: usize, options: [(&str, M); N]) -> Self {
        self.card(|card| {
            card.row(|mut row| {
                for (at, (label, message)) in options.into_iter().enumerate() {
                    let tone = if at == chosen {
                        Tone::Usual
                    } else {
                        Tone::Quiet
                    };
                    row = row.button(label, message, tone).margin(0);
                }
                row
            })
            .spacing(4)
        })
    }

    /// A number stepped down and up.
    pub fn stepper(self, title: &str, value: impl Into<String>, less: M, more: M) -> Self {
        let value = value.into();
        self.card(|card| {
            card.row(|row| {
                row.label(title, TextStyle::Body)
                    .margin(0)
                    .button("−", less, Tone::Quiet)
                    .weight(0)
                    .margin(0)
                    .label(value, TextStyle::Body)
                    .weight(0)
                    .margin(0)
                    .button("+", more, Tone::Quiet)
                    .weight(0)
                    .margin(0)
            })
            .align(Align::Middle)
        })
        .margin(2)
    }

    /// A time of day, its hours and minutes stepped apart. `minutes` count from midnight, and
    /// `set` is given what a step makes of them.
    pub fn time(mut self, minutes: u32, set: impl Fn(u32) -> M) -> Self {
        let words = self.words;
        let names = [words.hour, words.minute];
        for (title, (_, value, less, more)) in names.into_iter().zip(steps::time(minutes)) {
            self = self.stepper(title, value, set(less), set(more));
        }
        self
    }

    /// A date, its year, month and day stepped apart. A day the new month lacks becomes its
    /// last.
    pub fn date(mut self, date: Date, set: impl Fn(Date) -> M) -> Self {
        let words = self.words;
        let names = [words.year, words.month, words.day];
        for (title, (_, value, less, more)) in names.into_iter().zip(steps::date(date)) {
            self = self.stepper(title, value, set(less), set(more));
        }
        self
    }

    /// One line to type into. `typed` makes the message for each key.
    #[deprecated(note = "use `field`, which has a cursor")]
    pub fn input(self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.line(value, hint, Typing::Keys(typed), false)
    }

    /// An [`Page::input`] for what is not to be seen or copied.
    #[deprecated(note = "use `secret_field`, which has a cursor")]
    pub fn password(self, value: &str, hint: &str, typed: fn(Typed) -> M) -> Self {
        self.line(value, hint, Typing::Keys(typed), true)
    }

    /// One line to edit, with a cursor a tap moves. `changed` is given the new text.
    pub fn field(self, value: &str, hint: &str, changed: fn(String) -> M) -> Self {
        self.line(value, hint, Typing::Whole(changed), false)
    }

    /// A [`Page::field`] for what is not to be seen or copied.
    pub fn secret_field(self, value: &str, hint: &str, changed: fn(String) -> M) -> Self {
        self.line(value, hint, Typing::Whole(changed), true)
    }

    fn line(self, value: &str, hint: &str, typed: Typing<M>, secret: bool) -> Self {
        self.block(Block::Input {
            value: value.into(),
            hint: hint.into(),
            typed,
            keys: Keys::Text,
            submit: None,
            secret,
        })
    }

    /// Which keys the keyboard shows for the field just added.
    pub fn keyboard(mut self, keys: Keys) -> Self {
        if let Some(Block::Input { keys: now, .. }) =
            self.tree.last_mut().map(|node| &mut node.block)
        {
            *now = keys;
        }
        self
    }

    /// What Enter gives in the field just added.
    pub fn submit(mut self, message: M) -> Self {
        if let Some(Block::Input { submit, .. }) = self.tree.last_mut().map(|node| &mut node.block)
        {
            *submit = Some(message);
        }
        self
    }

    /// Lines to type into, filling what is left of the screen. The keyboard comes up with it.
    #[deprecated(note = "use `text_area`, which has a cursor")]
    pub fn editor(self, value: &str, typed: fn(Typed) -> M) -> Self {
        self.lines(value, Typing::Keys(typed))
    }

    /// An [`Page::editor`] with a cursor a tap moves. `changed` is given the new text.
    pub fn text_area(self, value: &str, changed: fn(String) -> M) -> Self {
        self.lines(value, Typing::Whole(changed))
    }

    fn lines(self, value: &str, typed: Typing<M>) -> Self {
        self.block(Block::Editor {
            value: value.into(),
            typed,
        })
    }
}
