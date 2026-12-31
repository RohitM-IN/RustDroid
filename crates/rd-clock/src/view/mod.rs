//! What Clock looks like: a tab a file, under the bar all share.

mod alarm;
mod drop_down;
mod editor;
mod figures;
mod select;
mod settings;
mod stopwatch;
mod timer;
mod world;

use crate::model::{Clock, Over};
use crate::{ALARM, Message, STOPWATCH, TABS, TIMER, WORLD};
use rd_sdk::design::{Icon, Page};

const SYMBOLS: [Icon; 4] = [Icon::Alarm, Icon::Globe, Icon::Stopwatch, Icon::Hourglass];

impl Clock {
    pub(super) fn screen(&self) -> Page<Message> {
        if let Some(id) = self.ringing {
            return self.ringing_page(id);
        }
        if let Some(draft) = &self.draft {
            return self.editor(draft);
        }
        match &self.over {
            Over::Settings(open) => return self.settings_page(*open),
            Over::Select(chosen) => return self.select_page(chosen),
            Over::Nothing | Over::Menu => {}
        }
        if self.choosing_city {
            return self.cities_to_choose();
        }
        let places = std::array::from_fn(|at| (SYMBOLS[at], TABS[at], Message::Tab(at)));
        let mut page = Page::new(TABS[self.tab]).nav_symbols::<4>(self.tab, places);
        if let Some((text, _)) = &self.toast {
            page = page.toast(text);
        }
        match self.tab {
            ALARM => self.alarm_tab(page),
            WORLD => self.world_tab(page),
            STOPWATCH => self.stopwatch_tab(page),
            TIMER => self.timer_tab(page),
            _ => page,
        }
    }
}
