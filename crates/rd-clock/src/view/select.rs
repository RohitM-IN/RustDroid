//! Choosing which alarms to delete.

use crate::Message;
use crate::alarms::{REPEATS, twelve};
use crate::model::Clock;
use rd_sdk::design::{Page, Tone, item};

impl Clock {
    pub(super) fn select_page(&self, chosen: &[u32]) -> Page<Message> {
        let title = match chosen.len() {
            0 => "Delete alarms".to_owned(),
            n => format!("{n} selected"),
        };
        let page = Page::new(title)
            .key("delete alarms")
            .close(Message::Back)
            .items(self.alarms.iter().map(|alarm| {
                let (hour, half) = twelve(alarm.hour);
                item(format!("{hour}:{:02} {half}", alarm.minute))
                    .detail(REPEATS[alarm.repeat])
                    .check(chosen.contains(&alarm.id), Message::Select(alarm.id))
            }));
        if chosen.is_empty() {
            page
        } else {
            page.button("Delete", Message::DeleteSelected, Tone::Danger)
        }
    }
}
