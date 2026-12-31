//! The page an alarm is set on: the wheels, then rows that open in place.

use super::drop_down::drop_down;
use super::figures::{Ink, figures, two_digits, wheel};
use crate::Message;
use crate::alarms::{REPEATS, SNOOZES, TONES};
use crate::date::date_of;
use crate::draft::{Draft, Row};
use crate::model::Clock;
use rd_sdk::design::{Page, Tone, item};

fn hour(value: u32) -> String {
    two_digits(if value == 0 { 12 } else { value })
}

fn half(value: u32) -> String {
    ["AM", "PM"][value as usize % 2].into()
}

/// A row that shows what is chosen of `names`, and drops them down when tapped.
fn choice(
    page: Page<Message>,
    row: Row,
    title: &str,
    names: &[&str],
    chosen: usize,
) -> Page<Message> {
    page.item(item(title).value(names[chosen]).tap(Message::Open(row)))
}

impl Clock {
    /// What the date row says.
    fn day_name(&self, draft: &Draft) -> String {
        if draft.set.repeat != 0 {
            return "Repeats".into();
        }
        let local = |seconds: u64| seconds.saturating_add_signed(i64::from(self.zone) * 60);
        let today = local(self.now.as_secs()) / 86_400;
        let rings = local(draft.alarm(self.now.as_secs(), self.zone).next) / 86_400;
        match rings.saturating_sub(today) {
            0 => "Today".into(),
            1 => "Tomorrow".into(),
            _ => {
                let date = date_of(rings);
                format!("{}/{}/{}", date.day, date.month, date.year)
            }
        }
    }

    pub(super) fn editor(&self, draft: &Draft) -> Page<Message> {
        let title = if draft.at.is_some() {
            "Edit alarm"
        } else {
            "New alarm"
        };
        let [hours, minutes, halves] = draft.wheels;
        let page = Page::new(title)
            .close(Message::Back)
            .confirm(Message::SaveAlarm)
            .drawing(figures(
                56,
                vec![vec![(
                    draft.until(self.now.as_secs(), self.zone),
                    22.0,
                    Ink::Text,
                )]],
            ))
            .row(|row| {
                row.drawing(wheel(0, hours, hour, "", |dy| Message::Roll(0, dy)))
                    .drawing(wheel(1, minutes, two_digits, "", |dy| Message::Roll(1, dy)))
                    .drawing(wheel(2, halves, half, "", |dy| Message::Roll(2, dy)))
            });
        let set = &draft.set;
        let page = page.card(|card| {
            let card = choice(card, Row::Repeat, "Repeat", &REPEATS, set.repeat)
                .divider()
                .item(
                    item("Date")
                        .value(self.day_name(draft))
                        .tap(Message::Open(Row::Date)),
                );
            if draft.open != Some(Row::Date) {
                return card;
            }
            let chosen = date_of(set.day);
            let sunday = self.settings.sunday;
            card.calendar_from(sunday, chosen, draft.month, Message::Month, Message::Day)
        });
        let page = page.card(|card| {
            let label = item("Label")
                .value(set.label.clone())
                .tap(Message::Open(Row::Label));
            let mut card = card.item(label);
            if draft.open == Some(Row::Label) {
                card = card.field(&set.label, "Name of the alarm", Message::Label);
            }
            choice(card.divider(), Row::Tone, "Ringtone", &TONES, set.tone)
                .divider()
                .item(
                    item("Delete after it rings")
                        .detail("Removed when you stop it")
                        .switch(set.delete, Message::DeleteAfter),
                )
        });
        let names = SNOOZES.map(|snooze| snooze.0);
        let page = page.card(|card| choice(card, Row::Snooze, "Snooze", &names, set.snooze));
        let dropped = draft.open.and_then(|row| {
            let (title, names, chosen, pick): (_, &[&str], _, fn(usize) -> Message) = match row {
                Row::Repeat => ("Repeat", &REPEATS, set.repeat, Message::Repeat),
                Row::Tone => ("Ringtone", &TONES, set.tone, Message::Tone),
                Row::Snooze => ("Snooze", &names, set.snooze, Message::Snoozing),
                Row::Date | Row::Label => return None,
            };
            Some(drop_down(title, names, chosen, pick, Message::Open(row)))
        });
        let page = page.dialog(dropped);
        if draft.at.is_some() {
            page.button("Delete alarm", Message::DeleteAlarm, Tone::Danger)
        } else {
            page
        }
    }
}
