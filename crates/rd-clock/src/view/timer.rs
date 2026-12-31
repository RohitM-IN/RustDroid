//! The timer: wheels to set it by and ready-made ones, then what is left of it.

use super::figures::{Ink, figures, two_digits, wheel};
use crate::Message;
use crate::model::{Clock, PRESETS, span};
use rd_sdk::design::{Icon, Page, Tone, item};
use std::time::Duration;

/// Hours, minutes and seconds, all of them.
fn whole(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

impl Clock {
    pub(super) fn timer_tab(&self, page: Page<Message>) -> Page<Message> {
        if self.set.is_zero() {
            let [hours, minutes, seconds] = self.wheels;
            return page
                .row(|row| {
                    row.drawing(wheel(0, hours, two_digits, "H", |dy| Message::Roll(0, dy)))
                        .drawing(wheel(1, minutes, two_digits, "M", |dy| {
                            Message::Roll(1, dy)
                        }))
                        .drawing(wheel(2, seconds, two_digits, "S", |dy| {
                            Message::Roll(2, dy)
                        }))
                })
                .items(PRESETS.iter().enumerate().map(|(at, &length)| {
                    item(whole(length)).detail("Timer").tap(Message::Preset(at))
                }))
                .round(Icon::Play, Message::TimerStart, Tone::Usual);
        }
        // Rounded up, so that nought is only shown at the end.
        let left = self.left(self.now).as_millis().div_ceil(1000) as u64;
        let large = vec![(span(Duration::from_secs(left)), 104.0, Ink::Text)];
        let under = vec![(format!("of {}", span(self.set)), 17.0, Ink::Faint)];
        let page = page.drawing(figures(330, vec![large, under])).round(
            Icon::Stop,
            Message::TimerCancel,
            Tone::Quiet,
        );
        if self.timer.since.is_some() {
            page.round(Icon::Pause, Message::TimerPause, Tone::Usual)
        } else {
            page.round(Icon::Play, Message::TimerStart, Tone::Usual)
        }
    }
}
