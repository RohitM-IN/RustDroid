//! The alarms, and what shows while one rings.

use super::figures::{Ink, figures};
use crate::Message;
use crate::alarms::{MOST, REPEATS, snooze_left, twelve};
use crate::model::{Clock, Over};
use crate::store::TIMER_ID;
use rd_sdk::design::{Icon, Page, Tone, item, popup};

impl Clock {
    pub(super) fn alarm_tab(&self, page: Page<Message>) -> Page<Message> {
        let asked = (self.over == Over::Menu).then(|| {
            let asked = popup(Message::CloseMenu);
            let asked = if self.alarms.is_empty() {
                asked
            } else {
                asked.choice("Edit", Message::EditList, Tone::Quiet)
            };
            asked.choice("Settings", Message::ShowSettings, Tone::Quiet)
        });
        let page = page.more(Message::Menu).dialog(asked);
        let page = if self.alarms.is_empty() {
            page.empty("No alarms", "Choose + to add one")
        } else {
            let on = self.alarms.iter().filter(|a| a.on).count();
            let heading = match on {
                0 => "All alarms off".to_owned(),
                1 => "1 alarm on".to_owned(),
                _ => format!("{on} alarms on"),
            };
            let page = page.drawing(figures(80, vec![vec![(heading, 28.0, Ink::Faint)]]));
            page.items(self.alarms.iter().enumerate().map(|(at, alarm)| {
                let (hour, half) = twelve(alarm.hour);
                let named = if alarm.label.is_empty() {
                    String::new()
                } else {
                    format!("{}, ", alarm.label)
                };
                item(format!("{hour}:{:02} {half}", alarm.minute))
                    .detail(format!("{named}{}", REPEATS[alarm.repeat]))
                    .switch(alarm.on, Message::Toggle(at))
                    .hold(Message::Edit(at))
            }))
        };
        if self.alarms.len() < MOST {
            page.round(Icon::Add, Message::NewAlarm, Tone::Usual)
        } else {
            page
        }
    }

    /// Fills the screen until the alarm is put off or stopped, or the timer stopped.
    pub(super) fn ringing_page(&self, id: u32) -> Page<Message> {
        if id == TIMER_ID {
            let lines = vec![vec![("Time is up".to_owned(), 48.0, Ink::Text)]];
            return Page::new("Timer").drawing(figures(380, lines)).round(
                Icon::Stop,
                Message::Stop,
                Tone::Usual,
            );
        }
        let alarm = self.alarms.iter().find(|a| a.id == id);
        let (name, time, snooze) = alarm.map_or_else(Default::default, |alarm| {
            let (hour, half) = twelve(alarm.hour);
            let time = format!("{hour}:{:02} {half}", alarm.minute);
            (alarm.label.clone(), time, snooze_left(alarm).is_some())
        });
        let lines = vec![
            vec![(time, 80.0, Ink::Text)],
            vec![(name, 24.0, Ink::Faint)],
        ];
        let page = Page::new("Alarm").drawing(figures(380, lines));
        let page = if snooze {
            page.button("Snooze", Message::Snooze, Tone::Quiet)
        } else {
            page
        };
        page.round(Icon::Stop, Message::Stop, Tone::Usual)
    }
}
