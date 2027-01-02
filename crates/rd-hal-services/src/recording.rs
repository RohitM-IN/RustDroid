//! What is reported where there is no sensor: what a real phone's sensors measured as it was
//! held, turned, covered and set down, over and over.

use rd_interfaces::sensors::{Kind, Reading, proximity};

const RECORDED: &str = include_str!("recording.csv");
/// How long each line lasts, in milliseconds.
const STEP: u128 = 100;

/// Acceleration x, y and z, light, and whether something was near.
fn lines() -> impl Iterator<Item = [i32; 5]> {
    let data = RECORDED.lines().filter(|line| !line.starts_with('#'));
    data.filter_map(|line| {
        let mut fields = line.split(',').map(str::parse);
        let mut values = [0; 5];
        for value in &mut values {
            *value = fields.next()?.ok()?;
        }
        Some(values)
    })
}

/// The readings so many milliseconds after the start.
pub fn at(milliseconds: u128) -> Vec<Reading> {
    let count = lines().count().max(1) as u128;
    let line = lines().nth((milliseconds / STEP % count) as usize);
    let [x, y, z, light, near] = line.unwrap_or_default();
    let reading = |kind, values| Reading { kind, values };
    vec![
        reading(Kind::Accelerometer, vec![x, y, z]),
        reading(Kind::Light, vec![light]),
        reading(Kind::Proximity, vec![proximity(near != 0)]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recording_is_whole_and_goes_round() {
        let data = RECORDED.lines().filter(|line| !line.starts_with('#'));
        assert_eq!(lines().count(), data.count());
        assert!(lines().count() > 400);
        assert!(lines().any(|l| l[4] == 1) && lines().any(|l| l[4] == 0));
        let round = lines().count() as u128 * STEP;
        assert_eq!(at(round + 5), at(0));
    }
}
