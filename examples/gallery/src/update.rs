//! What each message changes.

use crate::msg::Msg;
use crate::state::{Ask, Gallery, NAMES};

impl Gallery {
    pub(crate) fn apply(&mut self, message: Msg) {
        match message {
            Msg::Show(tab) => self.tab = tab,
            Msg::Switch => self.switched = !self.switched,
            Msg::Check => self.checked = !self.checked,
            Msg::Press => self.presses += 1,
            Msg::Ask => self.asking = Some(Ask::Reset),
            Msg::Cancel => self.asking = None,
            Msg::Dialog(ask) => self.asking = Some(ask),
            Msg::Go(screen) => (self.screen, self.detail) = (Some(screen), false),
            Msg::Leave => self.screen = None,
            Msg::Place(place) => self.place = place,
            Msg::Email(email) => self.email = email,
            Msg::Message(message) => self.message = message,
            Msg::Send => self.message.clear(),
            Msg::Key(key) => self.typed(key),
            Msg::Gesture(gesture) => self.gesture(gesture),
            // Each step says how far it went.
            Msg::Dragged(by) => self.dragged = (self.dragged + by).clamp(0, 230),
            Msg::Select(at) => self.picks[at] = !self.picks[at],
            Msg::Sheet(up) => self.sheet = up,
            Msg::Refresh => self.refreshing = true,
            Msg::Refreshed => self.refreshing = false,
            Msg::Detail(open) => self.detail = open,
            Msg::Volume(volume) => self.volume = volume,
            Msg::Size(size) => self.size = size,
            Msg::Way(way) => self.way = way,
            Msg::Alarm(minutes) => self.alarm = minutes,
            Msg::Day(date) => self.date = Some(date),
            Msg::Reset => *self = Self::default(),
            Msg::Name(name) => self.name = name,
            Msg::Text(text) => self.text = text,
            Msg::Number(number) => self.number = number,
            Msg::Query(query) => self.query = query,
            Msg::Month(month) => self.month = Some(month),
            Msg::Move(from, to) => self.reorder(from, to),
            Msg::Open => self.open = !self.open,
            Msg::Pick(at) => {
                (self.picked, self.open) = (at, false);
                self.asking = None;
            }
            Msg::Secret(secret) => self.secret = secret,
            Msg::Chip(at) => self.chips[at] = !self.chips[at],
            Msg::Away(n) => self.swipe_away(n),
            Msg::Undo => self.bring_back(),
        }
    }

    fn reorder(&mut self, from: usize, to: usize) {
        let mut order = self.order.unwrap_or(NAMES);
        if from < to {
            order[from..=to].rotate_left(1);
        } else {
            order[to..=from].rotate_right(1);
        }
        self.order = Some(order);
    }

    fn swipe_away(&mut self, row: u32) {
        self.gone |= 1 << row;
        self.last = Some(row);
    }

    fn bring_back(&mut self) {
        if let Some(row) = self.last.take() {
            self.gone &= !(1 << row);
        }
    }
}
