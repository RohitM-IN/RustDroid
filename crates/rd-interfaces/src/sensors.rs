//! The `sensors` interface. Open to every application.

use super::*;

pub const NAME: &str = "rustdroid.sensors";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Three values, x, y and z, in thousandths of a metre per second squared.
    Accelerometer,
    /// One value, in thousandths of a lux.
    Light,
    /// One value, in thousandths of a centimetre, that says only near or far: see [`proximity`].
    Proximity,
}

/// How far a sensor that sees nothing near says it is.
const FAR: i32 = 5_000;

/// The value of a proximity reading, as Android phones report it: nothing, or five centimetres.
pub fn proximity(near: bool) -> i32 {
    if near { 0 } else { FAR }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub kind: Kind,
    pub values: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readings {
    pub readings: Vec<Reading>,
    /// Whether these are recorded values, there being no sensor.
    pub recorded: bool,
}

methods!("rustdroid.sensors" version 2 {
    Read = 0 (()) -> Readings;
});
