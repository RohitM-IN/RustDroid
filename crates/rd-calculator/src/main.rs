//! Calculator: a sum is typed and worked out, multiplying and dividing first.

mod sum;
mod view;

use rd_sdk::{App, Device, Screen};
use sum::{Calculator, LONGEST, show, work_out};

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
enum Message {
    Press(&'static str),
    Copy,
    Share,
}

impl App for Calculator {
    /// A mark for a finished sum, then the sum.
    fn save(&self) -> Option<Vec<u8>> {
        let mark = if self.done { '=' } else { ' ' };
        Some(format!("{mark}{}", self.sum).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let mut characters = saved.chars();
        self.done = characters.next() == Some('=');
        self.sum = characters.take(LONGEST).collect();
    }

    fn draw(&self, screen: &mut Screen) {
        screen.show(&self.view());
    }

    /// Holding the figures copies the answer.
    fn hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
        let held = self.view().held(rd_sdk::area(), x, y);
        if !matches!(held, Some(Message::Copy)) || self.sum.is_empty() {
            return false;
        }
        let answer = work_out(&self.sum).map_or_else(|| self.sum.clone(), show);
        if device.copy(&answer) {
            println!("[CALCULATOR] copied {answer}");
        }
        true
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        match self.view().tapped(rd_sdk::area(), x, y) {
            Some(Message::Press(key)) => {
                self.press(key);
                println!("[CALCULATOR] {}", self.sum);
            }
            Some(Message::Share) if !self.sum.is_empty() => {
                device.share(&work_out(&self.sum).map_or_else(|| self.sum.clone(), show));
            }
            Some(Message::Share | Message::Copy) | None => {}
        }
    }
}

fn main() {
    rd_sdk::run(Calculator::default())
}
