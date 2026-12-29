//! What an application needs to run on RustDroid. Implement [`App`] and give it to [`run`]:
//!
//! ```no_run
//! #[derive(Clone, PartialEq)]
//! struct Hello;
//!
//! impl rd_sdk::App for Hello {
//!     fn draw(&self, screen: &mut rd_sdk::Screen) {
//!         screen.title("Hello");
//!     }
//! }
//!
//! fn main() {
//!     rd_sdk::run(Hello)
//! }
//! ```

pub use rd_ui::icons::Glyph;
pub use rd_ui::keyboard::Typed;
pub use rd_ui::theme::Theme;
pub use rd_ui::time::civil;
pub use rd_ui::{Canvas, Font, Fonts, Rect};

/// The part of the screen an application has; the Home bar is below it.
pub const WIDTH: u32 = 720;
pub const HEIGHT: u32 = 1368;
/// Where the keyboard begins, when it is showing.
pub const KEYBOARD: u32 = HEIGHT - rd_ui::keyboard::HEIGHT;

mod storage;
pub use storage::Storage;
pub mod nav;
mod picture;
mod size;
mod text;
pub mod ui;
pub use picture::Picture;
pub use rd_interfaces::audio::Playback;
pub use rd_interfaces::index::Entry as Indexed;
pub use size::area;
pub use text::wrap;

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

    /// Whether the keyboard is showing. It covers the screen from [`KEYBOARD`] down, and what is
    /// typed on it is given to [`App::typed`].
    fn keyboard(&self) -> bool {
        false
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

    /// Called after input, and about once a second otherwise, while on screen. For what changes
    /// by itself, such as the answer to a permission question.
    fn update(&mut self, _device: &mut Device) {}

    /// Called when the application comes on screen again, and when it leaves it, which is the
    /// last it may hear before being stopped.
    fn visibility(&mut self, _visible: bool, _device: &mut Device) {}
}

/// What an application draws on. Call methods of `canvas` for anything not offered here.
pub struct Screen<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
}

impl Screen<'_> {
    pub fn title(&mut self, text: &str) {
        self.canvas
            .text(&self.fonts.semibold, text, 40, 66, 48.0, self.theme.text);
    }

    pub fn card(&mut self, area: Rect) {
        let theme = self.theme;
        self.canvas.round(area, 36.0, theme.card, theme.card_alpha);
    }

    /// One line in the text colour, centred across the screen.
    pub fn centred(&mut self, text: &str, y: u32, size: f32) {
        let x = WIDTH.saturating_sub(self.fonts.semibold.width(text, size)) / 2;
        self.canvas
            .text(&self.fonts.semibold, text, x, y, size, self.theme.text);
    }

    /// A box holding one line of text, showing `hint` while empty. A cursor follows the text
    /// of the one being typed in.
    pub fn field(&mut self, area: Rect, text: &str, hint: &str, typing: bool) {
        self.card(area);
        let font = &self.fonts.regular;
        let y = area.y + area.height.saturating_sub(38) / 2;
        let room = area.width.saturating_sub(64);
        // The end of a long line, where the typing is.
        let mut shown = text;
        while font.width(shown, 32.0) > room {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str();
        }
        if text.is_empty() {
            self.canvas
                .text(font, hint, area.x + 32, y, 32.0, self.theme.muted);
        } else {
            self.canvas
                .text(font, shown, area.x + 32, y, 32.0, self.theme.text);
        }
        if typing {
            let x = area.x + 32 + font.width(shown, 32.0) + 2;
            self.canvas.fill(Rect::new(x, y, 3, 40), self.theme.accent);
        }
    }

    /// A button with its label in the middle. Test taps with `area.contains(x, y)`.
    pub fn button(&mut self, area: Rect, label: &str) {
        let theme = self.theme;
        self.canvas
            .round(area, area.height as f32 / 2.0, theme.accent, 255);
        let font = &self.fonts.semibold;
        let x = area.x + area.width.saturating_sub(font.width(label, 30.0)) / 2;
        let y = area.y + area.height.saturating_sub(36) / 2;
        self.canvas.text(font, label, x, y, 30.0, theme.on_accent);
    }
}

/// What any application may know about the device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct System {
    /// The system's name and version.
    pub os: String,
    pub kernel: String,
    /// The kind of processor, and how many of them.
    pub arch: String,
    pub processors: usize,
    pub memory_total: u64,
    pub memory_free: u64,
    /// Time since the device started.
    pub uptime: Duration,
}

/// What the user can allow an application. It must be listed in the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    NetworkState,
    StorageInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Granted,
    /// Not allowed. Asking again may do nothing, if the user has refused for good.
    Refused,
    /// The question is on screen.
    Asking,
    /// Not decided; asking will put the question.
    NotAsked,
}

#[cfg(target_os = "linux")]
mod alarms;
#[cfg(target_os = "linux")]
mod audio;
#[cfg(target_os = "linux")]
mod index;
#[cfg(target_os = "linux")]
mod kept;
#[cfg(target_os = "linux")]
mod notifications;
#[cfg(target_os = "linux")]
mod runtime;
#[cfg(target_os = "linux")]
mod share;
#[cfg(target_os = "linux")]
pub use runtime::{Device, run};

#[cfg(not(target_os = "linux"))]
mod elsewhere {
    use super::{Access, App, Indexed, Permission};

    /// Applications run on RustDroid. This lets them be checked on other systems.
    pub struct Device;

    impl Device {
        pub fn copy(&mut self, _text: &str) -> bool {
            false
        }

        pub fn share(&mut self, _text: &str) {}

        pub fn received_text(&mut self) -> Option<String> {
            None
        }

        pub fn notify(&mut self, _id: u32, _title: &str, _text: &str) -> bool {
            false
        }

        pub fn cancel_notification(&mut self, _id: u32) -> bool {
            false
        }

        pub fn access(&mut self, _permission: Permission) -> Access {
            Access::Refused
        }

        pub fn ask(&mut self, _permission: Permission) -> Access {
            Access::Refused
        }

        pub fn files_version(&mut self) -> Option<u64> {
            None
        }

        pub fn files(&mut self) -> Option<(u64, Vec<Indexed>)> {
            None
        }

        pub fn free_storage(&mut self) -> Option<u64> {
            None
        }

        pub fn volumes(&mut self) -> Option<Vec<(String, u64)>> {
            None
        }

        pub fn networks(&mut self) -> Option<Vec<(String, bool)>> {
            None
        }

        pub fn online(&mut self) -> Option<bool> {
            None
        }

        pub fn system(&mut self) -> crate::System {
            crate::System::default()
        }

        pub fn set_alarm(&mut self, _id: u32, _at: std::time::SystemTime) -> bool {
            false
        }

        pub fn cancel_alarm(&mut self, _id: u32) -> bool {
            false
        }

        pub fn alarms(&mut self) -> Option<Vec<(u32, std::time::SystemTime)>> {
            None
        }

        pub fn fired_alarms(&mut self) -> Vec<u32> {
            Vec::new()
        }

        pub fn play(&mut self, _path: &std::path::Path, _title: &str) -> bool {
            false
        }

        pub fn pause(&mut self, _pause: bool) {}

        pub fn seek(&mut self, _ms: u64) {}

        pub fn set_volume(&mut self, _volume: u8) {}

        pub fn playback(&mut self) -> Option<crate::Playback> {
            None
        }

        pub fn storage(&self) -> crate::Storage {
            crate::Storage::at("data")
        }

        pub fn shared(&self) -> Option<crate::Storage> {
            None
        }
    }

    pub fn run(_app: impl App) -> ! {
        eprintln!("This application runs on RustDroid.");
        std::process::exit(1)
    }
}
#[cfg(not(target_os = "linux"))]
pub use elsewhere::{Device, run};
