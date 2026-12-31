//! The stopwatch: the time it has run, its buttons and the laps.

use super::figures::{Ink, figures};
use crate::Message;
use crate::model::{Clock, exact};
use rd_sdk::design::{Icon, Page, Tone, item};

impl Clock {
    pub(super) fn stopwatch_tab(&self, page: Page<Message>) -> Page<Message> {
        let passed = self.stopwatch.passed(self.now);
        let running = self.stopwatch.since.is_some();
        let text = exact(passed);
        // The noughts not reached yet are faint, as is the colon between them.
        let text = if passed.as_secs() < 3600 {
            text
        } else {
            format!("{text:0>8}")
        };
        let reached = text
            .find(|c: char| ('1'..='9').contains(&c))
            .unwrap_or(text.len());
        let (before, after) = text.split_once('.').unwrap_or((&text, ""));
        let split = reached.min(before.len());
        let runs = vec![
            (before[..split].to_owned(), 96.0, Ink::Faint),
            (before[split..].to_owned(), 96.0, Ink::Text),
            (".".to_owned(), 96.0, Ink::Accent),
            (after.to_owned(), 96.0, Ink::Text),
        ];
        let tall = if self.laps.is_empty() { 330 } else { 150 };
        let laps = self.laps.iter().enumerate();
        let page = page
            .drawing(figures(tall, vec![runs]))
            .items(laps.map(|(at, &lap)| {
                let number = self.laps.len() - at;
                item(exact(lap)).detail(format!("Lap {number}"))
            }));
        if running {
            page.round(Icon::Flag, Message::Lap, Tone::Quiet).round(
                Icon::Pause,
                Message::StartStop,
                Tone::Usual,
            )
        } else if passed.is_zero() {
            page.round(Icon::Play, Message::StartStop, Tone::Usual)
        } else {
            page.round(Icon::Reset, Message::Reset, Tone::Quiet).round(
                Icon::Play,
                Message::StartStop,
                Tone::Usual,
            )
        }
    }
}
