//! Hardware interfaces. Services depend on these traits, never on a particular driver.

use rd_interfaces::display::DisplayInfo;
use rd_interfaces::network::Interface;
use rd_interfaces::storage::Volume;
use std::io;

pub trait DisplayHal: Send + Sync {
    fn info(&self) -> io::Result<DisplayInfo>;

    /// Paints the whole screen one colour, given as `0xRRGGBB`.
    fn fill(&self, rgb: u32) -> io::Result<()>;
}

/// A key or button changing state. `value` is 0 released, 1 pressed, 2 repeating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: u16,
    pub value: i32,
}

pub trait KeySource: Send {
    fn name(&self) -> &str;

    /// Blocks until the next key or button change.
    fn next_key(&mut self) -> io::Result<Key>;
}

pub trait InputHal {
    /// Opens every input device this process is allowed to read.
    fn open_all(&self) -> io::Result<Vec<Box<dyn KeySource>>>;
}

pub trait StorageHal: Send + Sync {
    fn volume(&self, mount_point: &str) -> io::Result<Volume>;
}

pub trait NetworkHal: Send + Sync {
    fn interfaces(&self) -> io::Result<Vec<Interface>>;
}
