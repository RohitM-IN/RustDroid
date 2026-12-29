//! The sum and what it comes to, over the keys.

use crate::Message;
use crate::sum::{Calculator, operator, show, work_out};
use rd_sdk::ui::{Align, TextStyle, View, button, column, grid, key, row, space, strong, title};

const KEYS: [[&str; 4]; 5] = [
    ["C", "Del", "%", "÷"],
    ["7", "8", "9", "×"],
    ["4", "5", "6", "−"],
    ["1", "2", "3", "+"],
    ["±", "0", ".", "="],
];
impl Calculator {
    /// The sum and what it comes to, over the keys.
    pub(crate) fn view(&self) -> View<Message> {
        let sum = if self.sum.is_empty() { "0" } else { &self.sum };
        let answer = match work_out(&self.sum) {
            _ if self.done || !self.sum.contains(|c| operator(c) || c == '%') => String::new(),
            Some(value) => format!("= {}", show(value)),
            None => "No answer".into(),
        };
        let figures = column(vec![
            space().height(60),
            strong(sum, TextStyle::Figure)
                .shrink()
                .align(Align::End)
                .height(140),
            strong(answer, TextStyle::Result)
                .shrink()
                .muted()
                .align(Align::End),
        ])
        .pad(32, 0)
        .card()
        .hold(Message::Copy)
        .height(296);
        let keys = KEYS
            .iter()
            .map(|keys| {
                keys.iter()
                    .enumerate()
                    .map(|(at, &k)| key(k, at == 3).tap(Message::Press(k)))
                    .collect()
            })
            .collect();
        column(vec![
            row(vec![
                space().width(4),
                column(vec![space().height(66), title("Calculator")]),
                column(vec![
                    space().height(56),
                    button("Share").tap(Message::Share).height(80),
                    space(),
                ])
                .width(160),
            ])
            .height(180),
            figures,
            space().height(24),
            grid(keys, (8, 12)),
            space().height(40),
        ])
        .pad(36, 0)
    }
}
