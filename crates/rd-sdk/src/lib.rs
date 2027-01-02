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
pub use rd_ui::keyboard::{Keys, Typed};
pub use rd_ui::theme::Theme;
pub use rd_ui::time::civil;
pub use rd_ui::{Canvas, Font, Fonts, Rect, across, rect};

/// The part of the screen an application has; the Home bar is below it.
pub const WIDTH: u32 = 720;
pub const HEIGHT: u32 = 1368;
/// Where the keyboard begins, when it is showing.
pub fn keyboard_top() -> u32 {
    area().height.saturating_sub(rd_ui::keyboard::height())
}

mod trace;
pub use trace::report;
mod web;
pub use web::fetch;
mod fonts;
pub use fonts::fonts;
mod storage;
pub use storage::Storage;
pub mod design;
pub mod nav;
mod size;
mod slider;
mod text;
mod thumbnail;
pub mod view;
pub use rd_interfaces::audio::Playback;
pub use rd_interfaces::device::{sized, sizedf};
pub use rd_interfaces::downloads::{Download, State as DownloadState};
pub use rd_interfaces::index::Entry as Indexed;
pub use rd_interfaces::media::{Details as MediaDetails, Item as Media, Kind as MediaKind};
pub use rd_interfaces::network::Proxy;
pub use rd_picture::Picture;
pub use size::area;
pub use slider::{along, slider_on};
pub use text::wrap;
pub use thumbnail::Thumbnail;

mod app;
mod screen;
mod types;
pub use app::App;
pub use screen::Screen;
pub use types::{Access, Chosen, Permission, System, Work};

#[cfg(target_os = "linux")]
mod device;
#[cfg(target_os = "linux")]
mod runtime;
#[cfg(target_os = "linux")]
mod share;
#[cfg(target_os = "linux")]
pub use device::Device;
#[cfg(target_os = "linux")]
pub use runtime::run;

#[cfg(not(target_os = "linux"))]
mod elsewhere;
#[cfg(not(target_os = "linux"))]
pub use elsewhere::{Device, run};
