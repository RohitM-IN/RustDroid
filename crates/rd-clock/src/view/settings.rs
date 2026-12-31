//! The settings of the alarms and the timer.

use super::drop_down::drop_down;
use crate::Message;
use crate::alarms::TONES;
use crate::model::Clock;
use crate::settings::{Change, Choice, DURATIONS, WEEK_STARTS};
use rd_sdk::design::{Page, item};

/// What one of the rows that open offers.
struct List {
    title: &'static str,
    names: Vec<&'static str>,
    chosen: usize,
    pick: fn(usize) -> Change,
}

impl Clock {
    fn list(&self, choice: Choice) -> List {
        let set = self.settings;
        let (title, names, chosen, pick): (_, _, _, fn(usize) -> Change) = match choice {
            Choice::Tone => ("Default ringtone", TONES.to_vec(), set.tone, Change::Tone),
            Choice::Duration => (
                "Ring duration",
                DURATIONS.map(|duration| duration.0).to_vec(),
                set.duration,
                Change::Duration,
            ),
            Choice::Week => (
                "Start week on",
                WEEK_STARTS.to_vec(),
                usize::from(set.sunday),
                Change::Week,
            ),
            Choice::TimerTone => (
                "Ringtone",
                TONES.to_vec(),
                set.timer_tone,
                Change::TimerTone,
            ),
        };
        List {
            title,
            names,
            chosen,
            pick,
        }
    }

    /// The row of a list, showing what it is set to.
    fn list_row(&self, page: Page<Message>, choice: Choice) -> Page<Message> {
        let list = self.list(choice);
        let open = Message::Setting(Change::Open(choice));
        page.item(item(list.title).value(list.names[list.chosen]).tap(open))
    }

    pub(super) fn settings_page(&self, open: Option<Choice>) -> Page<Message> {
        let set = self.settings;
        let gradual = |on, change| {
            item("Gradually increase volume")
                .detail("Over the first half minute")
                .switch(on, Message::Setting(change))
        };
        let page = Page::new("Settings").back(Message::Back).header("Alarm");
        let page = page.card(|card| {
            let card = self.list_row(card, Choice::Tone).divider();
            let card = self.list_row(card, Choice::Duration).divider();
            let card = card
                .item(item("Alarm volume").value(format!("{}%", set.volume)))
                .slider(set.slid(), |done| Message::Setting(Change::Volume(done)))
                .divider()
                .item(gradual(set.gradual, Change::Gradual))
                .divider();
            self.list_row(card, Choice::Week)
        });
        let page = page.header("Timer").card(|card| {
            self.list_row(card, Choice::TimerTone)
                .divider()
                .item(gradual(set.timer_gradual, Change::TimerGradual))
        });
        page.dialog(open.map(|choice| {
            let list = self.list(choice);
            let pick = list.pick;
            drop_down(
                list.title,
                &list.names,
                list.chosen,
                |at| Message::Setting(pick(at)),
                Message::Setting(Change::Open(choice)),
            )
        }))
    }
}
