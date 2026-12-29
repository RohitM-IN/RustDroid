//! What an application written with the design system implements.

use crate::Device;
use crate::design::Page;
use std::time::Duration;

/// An application: its state, the page that shows it and what a message does to it.
pub trait App: Clone + PartialEq {
    type Msg: Clone;

    fn page(&self) -> Page<Self::Msg>;

    /// Something was chosen or typed.
    fn update(&mut self, message: Self::Msg, device: &mut Device);

    /// Called once, before the first page: the place to read what was saved.
    fn start(&mut self, _device: &mut Device) {}

    /// Where the user is, as the application leaves the screen. See [`crate::App::save`].
    fn save(&self) -> Option<Vec<u8>> {
        None
    }

    fn restore(&mut self, _saved: &[u8]) {}

    /// Called after input, and about once a second otherwise, while on screen.
    fn tick(&mut self, _device: &mut Device) {}

    /// How often [`App::tick`] is wanted, for what moves by itself.
    fn every(&self) -> Option<Duration> {
        None
    }

    /// The application came on screen, or is leaving it.
    fn visibility(&mut self, _visible: bool, _device: &mut Device) {}
}
