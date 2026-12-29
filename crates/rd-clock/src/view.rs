//! What Clock looks like: the tabs, the large figures and what belongs to each tab.

use super::*;
use rd_sdk::design::{Cell, Figures, Height, TextStyle, Tone};
use rd_ui::time::offset_name;

/// The two large buttons under the figures.
fn pair(left: &str, right: &str) -> Vec<Cell<Message>> {
    vec![
        Cell::button(left, Message::Left, Tone::Quiet),
        Cell::button(right, Message::Right, Tone::Usual),
    ]
}

impl Clock {
    pub(super) fn screen(&self) -> Page<Message> {
        let (figures, line) = &self.shown;
        let tabs = [
            (TABS[0], Message::Tab(0)),
            (TABS[1], Message::Tab(1)),
            (TABS[2], Message::Tab(2)),
        ];
        let mut large = Figures::default()
            .line(figures.as_str(), TextStyle::Display)
            .line(line.as_str(), TextStyle::Subtitle)
            .height(Height::Units(220));
        if self.tab == 0 {
            large = large.muted(offset_name(self.zone), TextStyle::Detail);
        }
        let page = Page::new("Clock").tabs(self.tab, tabs).figures(large);
        match self.tab {
            0 => page,
            1 => {
                let running = self.stopwatch.since.is_some();
                let left = if running { "Lap" } else { "Reset" };
                let right = if running { "Stop" } else { "Start" };
                let page = page.grid(2, Height::Units(56), pair(left, right));
                let laps = self.laps.iter().enumerate();
                page.items(laps.map(|(at, &lap)| {
                    let number = self.laps.len() - at;
                    rd_sdk::design::item(exact(lap)).detail(format!("Lap {number}"))
                }))
            }
            _ => {
                let running = self.timer.since.is_some();
                let right = if running { "Pause" } else { "Start" };
                let more = MORE.iter().enumerate();
                let more = more
                    .map(|(at, (_, label))| Cell::button(*label, Message::More(at), Tone::Quiet));
                page.grid(2, Height::Units(56), pair("Reset", right))
                    .gap()
                    .grid(3, Height::Units(48), more.collect())
            }
        }
    }
}
