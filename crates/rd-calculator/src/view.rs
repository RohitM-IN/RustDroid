//! The sum and what it comes to, over the keys.

use crate::Message;
use crate::sum::{Calculator, operator, show, work_out};
use rd_sdk::design::{Cell, Figures, Height, Page, TextStyle};

const KEYS: [[&str; 4]; 5] = [
    ["C", "Del", "%", "÷"],
    ["7", "8", "9", "×"],
    ["4", "5", "6", "−"],
    ["1", "2", "3", "+"],
    ["±", "0", ".", "="],
];

impl Calculator {
    pub(crate) fn screen(&self) -> Page<Message> {
        let sum = if self.sum.is_empty() { "0" } else { &self.sum };
        let answer = match work_out(&self.sum) {
            _ if self.done || !self.sum.contains(|c| operator(c) || c == '%') => String::new(),
            Some(value) => format!("= {}", show(value)),
            None => "No answer".into(),
        };
        // Holding the figures copies the answer.
        let figures = Figures::default()
            .line(sum, TextStyle::Figure)
            .muted(answer, TextStyle::Result)
            .at_end()
            .card()
            .height(Height::Units(148))
            .hold(Message::Copy);
        let keys = KEYS
            .iter()
            .flat_map(|row| row.iter().enumerate())
            .map(|(at, &key)| Cell::key(key, Message::Press(key), at == 3))
            .collect();
        Page::new("Calculator")
            .action("Share", Message::Share)
            .figures(figures)
            .grid(4, Height::Fill, keys)
    }
}
