//! Keys, buttons, absolute pointers and multi-touch screens from `/dev/input/event*`.

use evdev::{AbsoluteAxisCode, Device, EventSummary, SynchronizationCode};
use rd_hal::{InputEvent, InputHal, InputSource};
use rd_interfaces::window::Phase;
use std::fs;
use std::io;
use std::path::PathBuf;

/// What a driver reports, reduced to what we use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Raw {
    X(i32),
    Y(i32),
    Key(u16, i32),
    /// Which finger the touch reports that follow are about.
    Slot(i32),
    /// A number for the finger now in the slot, or -1 when it has been lifted.
    Tracking(i32),
    TouchX(i32),
    TouchY(i32),
    /// The end of one consistent set of changes.
    Report,
}

/// More fingers than this are ignored.
const FINGERS: usize = 10;

/// One finger of a touch screen, as the multi-touch protocol with slots describes it.
#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    position: [i32; 2],
    /// The finger the driver now has here, and the one last passed on.
    tracking: Option<i32>,
    reported: Option<i32>,
    moved: bool,
}

#[derive(Default)]
struct Touches {
    ranges: [(i32, i32); 2],
    current: usize,
    slots: [Slot; FINGERS],
}

impl Touches {
    fn report(&mut self, out: &mut Vec<InputEvent>) {
        let [x_range, y_range] = self.ranges;
        for (finger, slot) in (0..).zip(&mut self.slots) {
            let mut push = |phase| {
                out.push(InputEvent::Touch {
                    finger,
                    x: normalize(slot.position[0], x_range),
                    y: normalize(slot.position[1], y_range),
                    phase,
                });
            };
            if slot.tracking != slot.reported {
                if slot.reported.is_some() {
                    push(Phase::Up);
                }
                if slot.tracking.is_some() {
                    push(Phase::Down);
                }
                slot.reported = slot.tracking;
            } else if slot.moved && slot.tracking.is_some() {
                push(Phase::Move);
            }
            slot.moved = false;
        }
    }
}

/// Turns driver reports into events, scaling positions to the full `u16` range.
#[derive(Default)]
struct Decoder {
    /// Minimum and maximum of each axis. `None` for devices that are not absolute pointers.
    ranges: Option<[(i32, i32); 2]>,
    position: [i32; 2],
    moved: bool,
    keys: Vec<InputEvent>,
    /// `Some` for touch screens, whose single-pointer imitation is then ignored.
    touches: Option<Touches>,
}

fn normalize(value: i32, (min, max): (i32, i32)) -> u16 {
    let span = (i64::from(max) - i64::from(min)).max(1);
    let offset = (i64::from(value) - i64::from(min)).clamp(0, span);
    (offset * i64::from(u16::MAX) / span) as u16
}

impl Decoder {
    /// Adds completed events to `out`. A movement precedes the buttons of the same report, so
    /// that a click is seen at its new position.
    fn feed(&mut self, raw: Raw, out: &mut Vec<InputEvent>) {
        if let Some(touches) = &mut self.touches {
            let slot = touches.slots.get_mut(touches.current);
            match (raw, slot) {
                (Raw::Slot(value), _) => touches.current = value.try_into().unwrap_or(FINGERS),
                (Raw::Tracking(value), Some(slot)) => {
                    slot.tracking = (value >= 0).then_some(value);
                }
                (Raw::TouchX(value), Some(slot)) => (slot.position[0], slot.moved) = (value, true),
                (Raw::TouchY(value), Some(slot)) => (slot.position[1], slot.moved) = (value, true),
                (Raw::Report, _) => touches.report(out),
                _ => {}
            }
        }
        match raw {
            Raw::X(value) => (self.position[0], self.moved) = (value, true),
            Raw::Y(value) => (self.position[1], self.moved) = (value, true),
            Raw::Key(code, value) => self.keys.push(InputEvent::Key { code, value }),
            Raw::Report => {
                if let (true, Some([x, y])) = (self.moved, self.ranges) {
                    out.push(InputEvent::Pointer {
                        x: normalize(self.position[0], x),
                        y: normalize(self.position[1], y),
                    });
                }
                self.moved = false;
                out.append(&mut self.keys);
            }
            Raw::Slot(_) | Raw::Tracking(_) | Raw::TouchX(_) | Raw::TouchY(_) => {}
        }
    }
}

struct Source {
    name: String,
    device: Device,
    decoder: Decoder,
}

impl InputSource for Source {
    fn name(&self) -> &str {
        &self.name
    }

    fn next_events(&mut self) -> io::Result<Vec<InputEvent>> {
        let mut out = Vec::new();
        while out.is_empty() {
            for event in self.device.fetch_events()? {
                let raw = match event.destructure() {
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_X, v) => Raw::X(v),
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_Y, v) => Raw::Y(v),
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_SLOT, v) => Raw::Slot(v),
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_TRACKING_ID, v) => {
                        Raw::Tracking(v)
                    }
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_POSITION_X, v) => {
                        Raw::TouchX(v)
                    }
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_MT_POSITION_Y, v) => {
                        Raw::TouchY(v)
                    }
                    EventSummary::Key(_, code, value) => Raw::Key(code.0, value),
                    EventSummary::Synchronization(_, SynchronizationCode::SYN_REPORT, _) => {
                        Raw::Report
                    }
                    _ => continue,
                };
                self.decoder.feed(raw, &mut out);
            }
        }
        Ok(out)
    }
}

/// The X and Y ranges, and the current position.
type Axes = ([(i32, i32); 2], [i32; 2]);

/// Only devices with absolute X and Y axes have them.
fn absolute_axes(device: &Device) -> Option<Axes> {
    let mut found = [None, None];
    for (axis, info) in device.get_absinfo().ok()? {
        let index = match axis {
            AbsoluteAxisCode::ABS_X => 0,
            AbsoluteAxisCode::ABS_Y => 1,
            _ => continue,
        };
        found[index] = Some(((info.minimum(), info.maximum()), info.value()));
    }
    let [Some((x, at_x)), Some((y, at_y))] = found else {
        return None;
    };
    Some(([x, y], [at_x, at_y]))
}

/// Only multi-touch screens have these axes.
fn touches(device: &Device) -> Option<Touches> {
    let mut ranges = [None, None];
    let mut current = None;
    for (axis, info) in device.get_absinfo().ok()? {
        let range = Some((info.minimum(), info.maximum()));
        match axis {
            AbsoluteAxisCode::ABS_MT_SLOT => current = usize::try_from(info.value()).ok(),
            AbsoluteAxisCode::ABS_MT_POSITION_X => ranges[0] = range,
            AbsoluteAxisCode::ABS_MT_POSITION_Y => ranges[1] = range,
            _ => {}
        }
    }
    let [Some(x), Some(y)] = ranges else {
        return None;
    };
    Some(Touches {
        ranges: [x, y],
        current: current?,
        ..Touches::default()
    })
}

pub struct Evdev {
    pub devices: PathBuf,
}

impl Default for Evdev {
    fn default() -> Self {
        Self {
            devices: "/dev/input".into(),
        }
    }
}

impl InputHal for Evdev {
    fn open_all(&self) -> io::Result<Vec<Box<dyn InputSource>>> {
        let mut sources: Vec<Box<dyn InputSource>> = Vec::new();
        for entry in fs::read_dir(&self.devices)? {
            let path = entry?.path();
            let file_name = path.file_name().unwrap_or_default().to_string_lossy();
            if !file_name.starts_with("event") {
                continue;
            }
            let Ok(device) = Device::open(&path) else {
                continue;
            };
            let name = device
                .name()
                .map_or_else(|| file_name.into_owned(), Into::into);
            let mut decoder = Decoder {
                touches: touches(&device),
                ..Decoder::default()
            };
            if decoder.touches.is_none()
                && let Some((ranges, position)) = absolute_axes(&device)
            {
                // The kernel omits an axis that has not changed.
                (decoder.ranges, decoder.position) = (Some(ranges), position);
            }
            sources.push(Box::new(Source {
                name,
                device,
                decoder,
            }));
        }
        Ok(sources)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_follows_its_movement() {
        let mut decoder = Decoder {
            ranges: Some([(0, 100), (0, 100)]),
            ..Decoder::default()
        };
        let mut out = Vec::new();
        for raw in [Raw::Key(272, 1), Raw::X(100), Raw::Report] {
            decoder.feed(raw, &mut out);
        }
        let click = InputEvent::Key {
            code: 272,
            value: 1,
        };
        assert_eq!(out, [InputEvent::Pointer { x: u16::MAX, y: 0 }, click]);
    }

    #[test]
    fn each_finger_goes_down_moves_and_lifts() {
        let mut decoder = Decoder {
            touches: Some(Touches {
                ranges: [(0, 100), (0, 100)],
                ..Touches::default()
            }),
            ..Decoder::default()
        };
        let mut feed = |raws: &[Raw]| {
            let mut out = Vec::new();
            raws.iter().for_each(|&raw| decoder.feed(raw, &mut out));
            out
        };
        let touch = |finger, x, phase| InputEvent::Touch {
            finger,
            x,
            y: 0,
            phase,
        };
        use Raw::{Report, Slot, TouchX, Tracking};
        let down = feed(&[Tracking(7), TouchX(100), Slot(1), Tracking(8), Report]);
        assert_eq!(
            down,
            [touch(0, u16::MAX, Phase::Down), touch(1, 0, Phase::Down)]
        );
        assert_eq!(
            feed(&[TouchX(100), Report]),
            [touch(1, u16::MAX, Phase::Move)]
        );
        let up = feed(&[Slot(0), Tracking(-1), Report]);
        assert_eq!(up, [touch(0, u16::MAX, Phase::Up)]);
        // Fingers beyond those kept, and reports with nothing new, say nothing.
        assert!(feed(&[Slot(99), Tracking(9), Report]).is_empty());
    }

    #[test]
    fn positions_are_scaled_and_clamped() {
        assert_eq!(normalize(-5, (0, 10)), 0);
        assert_eq!(normalize(15, (0, 10)), u16::MAX);
        assert_eq!(normalize(0, (-10, 10)), u16::MAX / 2);
        assert_eq!(normalize(3, (3, 3)), 0);
    }
}
