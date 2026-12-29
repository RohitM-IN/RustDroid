//! What is reported where there is no sensor: a device lying flat that is picked up, held and
//! put down again, over and over.

use rd_interfaces::sensors::{Kind, Reading};

/// Each a second long: acceleration x, y and z, then light, all in thousandths.
const SECONDS: [[i32; 4]; 8] = [
    [0, 0, 9_807, 320_000],
    [0, 0, 9_807, 320_000],
    [120, 2_900, 9_370, 305_000],
    [210, 6_100, 7_680, 290_000],
    [180, 6_900, 6_970, 285_000],
    [150, 6_800, 7_060, 285_000],
    [80, 3_400, 9_200, 300_000],
    [0, 0, 9_807, 320_000],
];

pub fn at(second: u64) -> Vec<Reading> {
    let [x, y, z, light] = SECONDS[(second % SECONDS.len() as u64) as usize];
    vec![
        Reading {
            kind: Kind::Accelerometer,
            values: vec![x, y, z],
        },
        Reading {
            kind: Kind::Light,
            values: vec![light],
        },
    ]
}
