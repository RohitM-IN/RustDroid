//! Clock: the time, a stopwatch and a timer. The stopwatch and timer are kept, so they go on
//! though the system stops this application, and an alarm brings it back when the timer is up.

mod alarm;
mod model;
mod view;

use alarm::ring;
use model::{Clock, exact, since_1970};
use rd_sdk::{App, Device, Screen};
use rd_ui::time::{clock, offset};
use std::time::Duration;

const TABS: [&str; 3] = ["Clock", "Stopwatch", "Timer"];

/// What the timer can be given more of, in seconds.
const MORE: [(u64, &str); 3] = [(10, "+10 s"), (60, "+1 min"), (600, "+10 min")];

const LAPS: usize = 8;

/// The timer's alarm.
const ALARM: u32 = 1;

/// Where the stopwatch and timer are kept.
const STATE: &str = "state";

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
enum Message {
    /// By its place in [`TABS`].
    Tab(usize),
    /// The two large buttons: what they do depends on the tab.
    Left,
    Right,
    /// Gives the timer more, by its place in [`MORE`].
    More(usize),
}

impl App for Clock {
    fn start(&mut self, device: &mut Device) {
        self.zone = offset();
        if let Ok(Some(state)) = device.storage().read(STATE) {
            self.restore(&String::from_utf8_lossy(&state));
        }
        // Nothing counts as kept yet, so the alarm is set again should it have been lost.
        self.refresh(device);
    }

    fn draw(&self, screen: &mut Screen) {
        screen.show(&self.view());
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        if let Some(chosen) = self.view().tapped(rd_sdk::area(), x, y) {
            self.press(chosen, since_1970());
        }
        self.keep(device);
    }

    fn every(&self) -> Option<Duration> {
        let running = (self.tab == 1 && self.stopwatch.since.is_some())
            || (self.tab == 2 && self.timer.since.is_some());
        running.then_some(Duration::from_millis(50))
    }

    fn update(&mut self, device: &mut Device) {
        // Asked only where it shows: a running stopwatch comes here many times a second.
        if self.tab == 0 {
            self.zone = offset();
        }
        self.refresh(device);
    }
}

fn main() {
    rd_sdk::run(Clock::default())
}
