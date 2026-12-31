//! The trait an application implements.

use crate::{Device, Keys, Screen, Typed};
use std::time::Duration;

/// An application: its state, how it is drawn and what a tap does to it.
///
/// The screen is redrawn only when the state has changed, which is why it must be comparable.
pub trait App: Clone + PartialEq {
    fn draw(&self, screen: &mut Screen);

    /// The user tapped at `x`, `y`.
    fn tap(&mut self, _x: i32, _y: i32, _device: &mut Device) {}

    /// A finger rested at `x`, `y`. `true` if that did something, so lifting it is not a tap.
    fn hold(&mut self, _x: i32, _y: i32, _device: &mut Device) -> bool {
        false
    }

    /// The user swiped in from a side: leave whatever was last opened. `false` if nothing was,
    /// which takes them home.
    fn back(&mut self) -> bool {
        false
    }

    /// Called once, before the first picture: the place to read what was saved.
    fn start(&mut self, _device: &mut Device) {}

    /// What is showing, as the application leaves the screen: where the user is, not what is
    /// already kept in storage. It may be at most 16 KiB.
    fn save(&self) -> Option<Vec<u8>> {
        None
    }

    /// Given after [`App::start`] what [`App::save`] returned, if the system stopped the
    /// application in between. Not after the user force stops it, or a restart of the device.
    fn restore(&mut self, _saved: &[u8]) {}

    /// A finger came down at `x`, `y`. `true` to keep hold of it, as a slider does: it is then
    /// reported to [`App::slide`] and [`App::release`], and is not a tap or a drag.
    fn grab(&mut self, _x: i32, _y: i32) -> bool {
        false
    }

    /// The finger that was grabbed moved.
    fn slide(&mut self, _x: i32, _y: i32, _device: &mut Device) {}

    /// The finger that was grabbed was lifted.
    fn release(&mut self, _x: i32, _y: i32, _device: &mut Device) {}

    /// A finger dragged `dy` pixels down the screen (up if negative). Such a touch is not a tap.
    fn drag(&mut self, _dy: i32) {}

    /// The same drag, `dx` pixels to the right.
    fn drag_across(&mut self, _dx: i32) {}

    /// A drag ended, having moved this far from where it began.
    fn swiped(&mut self, _dx: i32, _dy: i32) {}

    /// Whether two fingers zoom what is now shown. Without this each finger taps for itself.
    fn pinches(&self) -> bool {
        false
    }

    /// Two fingers moved apart or together: their distance is `scale` times what it was, and
    /// `x`, `y` is now half way between them. Moving both also drags.
    fn pinch(&mut self, _scale: f32, _x: i32, _y: i32) {}

    /// Whether the keyboard is showing. It covers the screen from [`crate::keyboard_top`] down, and what is
    /// typed on it is given to [`App::typed`].
    fn keyboard(&self) -> bool {
        false
    }

    /// Which keys the keyboard shows while it is up.
    fn keys(&self) -> Keys {
        Keys::Text
    }

    fn typed(&mut self, _typed: Typed, _device: &mut Device) {}

    /// The text the keyboard's copy key takes: what is being typed into.
    fn copy(&self) -> Option<String> {
        None
    }

    /// Whether what is pasted may break lines. Where not, breaks become spaces.
    fn multiline(&self) -> bool {
        false
    }

    /// For what moves by itself, such as a stopwatch: how often to call [`App::update`].
    fn every(&self) -> Option<Duration> {
        None
    }

    /// Does work left with [`Device::schedule`], on screen or not; the system starts the
    /// application for it if need be. `false` if it could not be done, to be tried again later.
    /// Nothing else happens meanwhile, so it must be quick, and what it changes that matters
    /// must be kept in storage or given by [`App::save`].
    fn work(&mut self, _id: u32, _device: &mut Device) -> bool {
        true
    }

    /// Called after input, and about once a second otherwise, while on screen. For what changes
    /// by itself, such as the answer to a permission question.
    fn update(&mut self, _device: &mut Device) {}

    /// Called when the application comes on screen again, and when it leaves it, which is the
    /// last it may hear before being stopped.
    fn visibility(&mut self, _visible: bool, _device: &mut Device) {}
}
