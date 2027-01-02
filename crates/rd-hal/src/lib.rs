//! Hardware interfaces. Services depend on these traits, never on a particular driver.

use rd_interfaces::network::Interface;
use rd_interfaces::power::Battery;
use rd_interfaces::sensors::Reading;
use rd_interfaces::storage::Volume;
use rd_interfaces::window::{Phase, Placement};
use std::io;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayInfo {
    pub width: u32,
    pub height: u32,
    /// Bytes per row, which may exceed the width.
    pub stride: u32,
}

/// An image on screen. `pixels` are XRGB8888 rows without padding, or ARGB8888 if `blend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<Vec<u8>>,
    /// The fourth byte of each pixel says how much it hides what is beneath.
    pub blend: bool,
    /// Drawn some other way than as it is, as while it moves.
    pub effect: Option<Effect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    /// How much of it is seen, out of 255.
    pub opacity: u8,
    /// Its size about its centre, in thousandths.
    pub scale: u16,
    /// Pixels right of its place, or left if negative.
    pub right: i32,
    /// Pixels below its place, or above if negative.
    pub down: i32,
}

/// The room the drawn pointer takes to the right of and below its position.
pub const POINTER_SIZE: (u32, u32) = (16, 24);

/// Everything that is on screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame {
    /// `0xRRGGBB`.
    pub background: u32,
    /// Bottom first. Parts outside the screen are cut off.
    pub layers: Vec<Layer>,
    /// The pointer, scaled to the full `u16` range, if it should be drawn.
    pub pointer: Option<(u16, u16)>,
    /// The areas that differ from the frame before. Only these need drawing.
    pub damage: Vec<Placement>,
    /// How many of 255 parts of the light are taken out of everything but the pointer, for a
    /// screen dimmed. A device with a backlight of its own would turn that down instead.
    pub dim: u8,
}

pub trait DisplayHal: Send + Sync {
    fn info(&self) -> io::Result<DisplayInfo>;

    /// Draws a frame and shows it.
    fn present(&self, frame: &Frame) -> io::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// A key or button changing state. `value` is 0 released, 1 pressed, 2 repeating.
    Key { code: u16, value: i32 },
    /// An absolute pointer, scaled to the full `u16` range in each direction.
    Pointer { x: u16, y: u16 },
    /// A finger on a touch screen, scaled like a pointer. `finger` tells fingers that are down
    /// at once apart.
    Touch {
        finger: u8,
        x: u16,
        y: u16,
        phase: Phase,
    },
}

pub trait InputSource: Send {
    fn name(&self) -> &str;

    /// Blocks until the device has something to report.
    fn next_events(&mut self) -> io::Result<Vec<InputEvent>>;
}

pub trait InputHal {
    /// Opens every input device this process is allowed to read.
    fn open_all(&self) -> io::Result<Vec<Box<dyn InputSource>>>;
}

pub trait StorageHal: Send + Sync {
    fn volume(&self, mount_point: &str) -> io::Result<Volume>;
}

pub trait NetworkHal: Send + Sync {
    fn interfaces(&self) -> io::Result<Vec<Interface>>;
}

pub trait PowerHal: Send + Sync {
    /// Nothing, if the machine has no battery.
    fn battery(&self) -> io::Result<Option<Battery>>;
}

pub trait SensorHal: Send + Sync {
    /// What the sensors measure now; empty if the machine has none.
    fn read(&self) -> io::Result<Vec<Reading>>;
}

/// A playback stream of interleaved signed 16-bit samples.
pub trait AudioOut: Send {
    /// Plays whole frames, waiting while there is no room for them.
    fn write(&mut self, samples: &[i16]) -> io::Result<()>;

    /// Frames written and not yet heard.
    fn delay(&self) -> u64;

    /// Waits until everything written has been heard.
    fn drain(&mut self) -> io::Result<()>;

    /// Silences at once, forgetting what has not been heard.
    fn stop(&mut self) -> io::Result<()>;
}

pub trait AudioHal: Send + Sync {
    fn open(&self, channels: u32, rate: u32) -> io::Result<Box<dyn AudioOut>>;
}
