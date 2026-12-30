//! The lock screen. Served by `rd-lockscreen`; only the system may ask.

use super::*;

pub const NAME: &str = "rustdroid.lock";

/// The shortest and longest a PIN may be, in digits.
pub const PIN_DIGITS: std::ops::RangeInclusive<usize> = 4..=12;

/// What came of giving a PIN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Done,
    Wrong,
    /// Too many wrong ones: none is tried for this many seconds.
    Wait(u32),
}

methods!("rustdroid.lock" version 1 {
    // Covers the screen until the user unlocks it.
    Lock = 0 (()) -> ();
    // Whether unlocking asks for a PIN.
    Secured = 1 (()) -> bool;
    // Replaces the PIN. The first is the present one, ignored if there is none; an empty second
    // removes it. Only Settings may ask.
    SetPin = 2 ((String, String)) -> Answer;
});
