//! Calculator: a sum is typed and worked out, multiplying and dividing first.

mod sum;
mod view;

use rd_sdk::Device;
use rd_sdk::design::{App, Page};
use sum::{Calculator, LONGEST, show, work_out};

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
enum Message {
    Press(&'static str),
    Copy,
    Share,
}

impl App for Calculator {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        self.screen()
    }

    fn update(&mut self, message: Message, device: &mut Device) {
        let answer = || work_out(&self.sum).map_or_else(|| self.sum.clone(), show);
        match message {
            Message::Press(key) => {
                self.press(key);
                println!("[CALCULATOR] {}", self.sum);
            }
            Message::Copy if !self.sum.is_empty() => {
                let answer = answer();
                if device.copy(&answer) {
                    println!("[CALCULATOR] copied {answer}");
                }
            }
            Message::Share if !self.sum.is_empty() => {
                device.share(&answer());
            }
            Message::Copy | Message::Share => {}
        }
    }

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
}

fn main() {
    rd_sdk::design::run(Calculator::default())
}
