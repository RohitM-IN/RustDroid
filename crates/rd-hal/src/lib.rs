//! Hardware interfaces. Services depend on these traits, never on a particular driver.

use rd_interfaces::display::DisplayInfo;
use rd_interfaces::network::Interface;
use rd_interfaces::storage::Volume;
use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub trait DisplayHal: Send + Sync {
    fn info(&self) -> io::Result<DisplayInfo>;

    /// Sets the whole screen behind the pointer to one colour, given as `0xRRGGBB`.
    fn fill(&self, rgb: u32) -> io::Result<()>;

    /// Shows an image, replacing any shown before. `pixels` are XRGB8888 rows without padding.
    /// Parts outside the screen are cut off.
    fn show(&self, image: Image) -> io::Result<()>;

    /// Shows the pointer at a position scaled to the full `u16` range.
    fn move_pointer(&self, x: u16, y: u16) -> io::Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// A key or button changing state. `value` is 0 released, 1 pressed, 2 repeating.
    Key { code: u16, value: i32 },
    /// An absolute pointer, scaled to the full `u16` range in each direction.
    Pointer { x: u16, y: u16 },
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
