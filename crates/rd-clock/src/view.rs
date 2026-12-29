//! What Clock looks like: the tabs, the large figures and what belongs to each tab.

use super::*;
use rd_sdk::ui::{Align, TextStyle, View, button, column, row, space, strong};
use rd_ui::time::offset_name;

/// The tab not chosen is a card, the chosen one a button.
fn tab(at: usize, chosen: usize) -> View<Message> {
    let name = TABS[at];
    let tab = if at == chosen {
        button(name)
    } else {
        strong(name, TextStyle::Action)
            .align(Align::Middle)
            .pad(0, 22)
            .card()
    };
    tab.tap(Message::Tab(at))
}

/// The two large buttons under the figures.
fn pair(left: &str, right: &str) -> View<Message> {
    row(vec![
        button(left).tap(Message::Left).width(284),
        space(),
        button(right).tap(Message::Right).width(284),
    ])
    .pad(68, 0)
    .height(112)
}

fn centred(text: impl Into<String>, style: TextStyle) -> View<Message> {
    strong(text, style).shrink().align(Align::Middle)
}

impl Clock {
    pub(super) fn view(&self) -> View<Message> {
        let (figures, line) = &self.shown;
        let tabs = row((0..TABS.len()).map(|at| tab(at, self.tab)).collect())
            .gap(8)
            .pad(36, 0);
        let mut parts = vec![
            space().height(56),
            tabs.height(80),
            space().height(164),
            centred(figures.as_str(), TextStyle::Display).height(200),
        ];
        let line = centred(line.as_str(), TextStyle::Subtitle).height(60);
        parts.push(line);
        match self.tab {
            0 => parts.push(centred(offset_name(self.zone), TextStyle::Detail)),
            1 => {
                let running = self.stopwatch.since.is_some();
                let left = if running { "Lap" } else { "Reset" };
                let right = if running { "Stop" } else { "Start" };
                parts.extend([space().height(80), pair(left, right), space().height(48)]);
                let laps = self.laps.iter();
                parts.extend(laps.map(|&lap| centred(exact(lap), TextStyle::Body).height(56)));
                parts.push(space());
            }
            _ => {
                let running = self.timer.since.is_some();
                let right = if running { "Pause" } else { "Start" };
                let more = MORE.iter().enumerate();
                let more = more.map(|(at, (_, label))| button(*label).tap(Message::More(at)));
                parts.extend([
                    space().height(80),
                    pair("Reset", right),
                    space().height(48),
                    row(more.collect()).gap(16).pad(68, 0).height(96),
                    space(),
                ]);
            }
        }
        column(parts)
    }
}
