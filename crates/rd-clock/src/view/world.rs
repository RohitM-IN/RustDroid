//! The time here and in other cities.

use super::figures::{Ink, figures};
use crate::Message;
use crate::alarms::twelve;
use crate::model::Clock;
use crate::world::CITIES;
use rd_sdk::design::{Icon, Page, Tone, item};
use rd_ui::time::{clock, offset_name};

impl Clock {
    /// Hours, minutes and seconds `zone` minutes ahead of UTC, before or after noon, and the
    /// date.
    fn time_in(&self, zone: i32) -> (String, &'static str, String) {
        let seconds = self
            .now
            .as_secs()
            .saturating_add_signed(i64::from(zone) * 60);
        let (hour, half) = twelve((seconds / 3600 % 24) as u32);
        let time = format!("{hour}:{:02}:{:02}", seconds / 60 % 60, seconds % 60);
        (time, half, clock(seconds).1)
    }

    /// The same without the seconds.
    fn short_in(&self, zone: i32) -> String {
        let (time, half, _) = self.time_in(zone);
        let time = time.rsplit_once(':').map_or("", |(short, _)| short);
        format!("{time} {half}")
    }

    pub(super) fn world_tab(&self, page: Page<Message>) -> Page<Message> {
        let (time, half, date) = self.time_in(self.zone);
        let large = vec![
            (time, 92.0, Ink::Text),
            (format!(" {half}"), 34.0, Ink::Text),
        ];
        let under = vec![
            vec![(offset_name(self.zone), 17.0, Ink::Faint)],
            vec![(date, 22.0, Ink::Text)],
        ];
        // Less room round the time once there are cities to list.
        let tall = if self.cities.is_empty() { 230 } else { 110 };
        let page = page
            .drawing(figures(tall, vec![large]))
            .drawing(figures(90, under))
            .items(self.cities.iter().enumerate().map(|(at, &city)| {
                let (name, zone) = CITIES[city];
                item(name)
                    .detail(offset_name(zone))
                    .value(self.short_in(zone))
                    .dismiss(Message::RemoveCity(at))
            }));
        page.round(Icon::Add, Message::Cities, Tone::Usual)
    }

    pub(super) fn cities_to_choose(&self) -> Page<Message> {
        let asked = self.query.to_lowercase();
        let found = CITIES
            .iter()
            .enumerate()
            .filter(|(_, city)| city.0.to_lowercase().contains(&asked));
        Page::new("Add a city")
            .close(Message::Back)
            .search(&self.query, Message::Search)
            .items(found.map(|(at, &(name, zone))| {
                item(name)
                    .detail(offset_name(zone))
                    .value(self.short_in(zone))
                    .tap(Message::AddCity(at))
            }))
    }
}
