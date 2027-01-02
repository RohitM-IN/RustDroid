//! Clock: alarms, the time here and elsewhere, a stopwatch and a timer. All are kept, so they
//! go on though the system stops this application, and the system brings it back when an alarm
//! or the timer is due.

mod alarms;
mod date;
mod draft;
mod model;
mod ring;
mod settings;
mod store;
mod view;
mod wheels;
mod world;

use draft::Row;
use model::{Clock, since_1970};
use rd_sdk::Device;
use rd_sdk::design::{App, Date, Page};
use rd_ui::time::offset;
use std::time::Duration;

/// In the order of the bar.
const TABS: [&str; 4] = ["Alarm", "World Clock", "Stopwatch", "Timer"];
const ALARM: usize = 0;
const WORLD: usize = 1;
const STOPWATCH: usize = 2;
const TIMER: usize = 3;

/// Where everything is kept.
const STATE: &str = "state";

/// What can be chosen on the screen.
#[derive(Clone, Debug)]
enum Message {
    /// By its place in [`TABS`].
    Tab(usize),
    StartStop,
    Lap,
    Reset,
    TimerStart,
    TimerPause,
    TimerCancel,
    /// Starts one of the ready-made timers.
    Preset(usize),
    /// A wheel moved by whole steps, or by a finger's travel in pixels.
    Step(usize, i32),
    Roll(usize, i32),
    NewAlarm,
    Edit(usize),
    Toggle(usize),
    /// Opens or closes a row of the editor.
    Open(Row),
    Repeat(usize),
    Tone(usize),
    Snoozing(usize),
    DeleteAfter,
    Label(String),
    Month(Date),
    Day(Date),
    SaveAlarm,
    DeleteAlarm,
    /// Answers a ringing alarm.
    Snooze,
    Stop,
    Search(String),
    /// Opens and closes the menu of the alarms.
    Menu,
    CloseMenu,
    ShowSettings,
    Setting(settings::Change),
    /// Begins choosing alarms to delete.
    EditList,
    /// By its number with the system.
    Select(u32),
    DeleteSelected,
    /// Leaves a page that lies over the tabs.
    Back,
    Cities,
    AddCity(usize),
    RemoveCity(usize),
}

impl App for Clock {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        self.screen()
    }

    fn start(&mut self, device: &mut Device) {
        self.zone = offset();
        if let Ok(Some(state)) = device.storage().read(STATE) {
            self.restore(&String::from_utf8_lossy(&state));
        }
        // Nothing counts as kept yet, so the alarms are set again should they have been lost.
        self.refresh(device);
        self.take_buttons(device);
    }

    fn visibility(&mut self, visible: bool, device: &mut Device) {
        if visible {
            self.take_buttons(device);
        }
    }

    fn update(&mut self, message: Message, device: &mut Device) {
        // The sound ends with the answer to it.
        if matches!(message, Message::Snooze | Message::Stop) {
            device.pause(true);
        }
        self.press(message, since_1970());
        self.refresh(device);
    }

    fn every(&self) -> Option<Duration> {
        let stopwatch = self.tab == STOPWATCH && self.stopwatch.since.is_some();
        let timer = self.tab == TIMER && self.timer.since.is_some();
        (stopwatch || timer).then_some(Duration::from_millis(50))
    }

    fn tick(&mut self, device: &mut Device) {
        // Asked only where it shows: a running stopwatch comes here many times a second.
        if self.tab != STOPWATCH {
            self.zone = offset();
        }
        self.refresh(device);
    }
}

impl Clock {
    /// Does what was pressed on its notifications.
    fn take_buttons(&mut self, device: &mut Device) {
        let pressed = device.pressed_actions();
        if pressed.is_empty() {
            return;
        }
        for (id, _) in pressed {
            self.pressed(id, since_1970());
        }
        self.refresh(device);
    }
}

fn main() {
    rd_sdk::design::run(Clock::default())
}
