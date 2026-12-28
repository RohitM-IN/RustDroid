//! A web browser laid out as on a phone: the address at the top, the page, and a row of buttons
//! in reach of a thumb. Servo does the rest; see `engine`.
//!
//! - `browser`: what the application is doing, and what taps and keys do to it.
//! - `ui`: what is on the screen, and what is where.
//! - `engine`: Servo and its tabs.
//! - `address`, `history`: where typed text leads, and the sites visited.

mod address;
mod browser;
mod engine;
mod history;
mod ui;

fn main() {
    rd_sdk::run(browser::Browser::new())
}
