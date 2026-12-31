//! The design system: an application says what is on a screen, and the system decides how large
//! it is, where it goes and how it scrolls. There are no coordinates, sizes or hit testing.
//!
//! ```ignore
//! #[derive(Clone, PartialEq, Default)]
//! struct Lamp { on: bool }
//!
//! #[derive(Clone)]
//! enum Msg { Toggle }
//!
//! impl rd_sdk::design::App for Lamp {
//!     type Msg = Msg;
//!     fn page(&self) -> Page<Msg> {
//!         Page::new("Lamp").item(item("Power").switch(self.on, Msg::Toggle))
//!     }
//!     fn update(&mut self, Msg::Toggle: Msg, _device: &mut Device) {
//!         self.on = !self.on;
//!     }
//! }
//!
//! fn main() {
//!     rd_sdk::design::run(Lamp::default())
//! }
//! ```
//!
//! What is where:
//!
//! - What a page is made of: `page` (the screen and its bar), `content` (what goes on it),
//!   `tree` (what holds it),
//!   `item` (a row) and `dialog` (a question over it).
//! - `units`: sizes that do not depend on the screen.
//! - `layout/`: where each part goes, and (`touch`) what a touch means.
//! - `paint/`: what it looks like, through the theme's look. `cache` keeps what was drawn.
//! - `host/`: running an application written this way.

mod block;
mod cache;
mod content;
mod dialog;
mod edit;
mod host;
mod icon;
mod item;
mod layout;
mod measure;
mod page;
mod paint;
mod parts;
mod steps;
mod tree;
mod units;
mod words;

pub use block::{Align, Height, Justify};
pub use cache::Cache;
pub use content::Figures;
pub use content::Piece;
pub use dialog::{Dialog, dialog, menu, popup};
pub use edit::apply as type_at;
pub use host::{App, run};
pub use icon::Icon;
pub use item::{Art, Item, item};
pub use layout::{DIALOG, Hit, Layout};
pub use measure::{Measure, Ruler};
pub use page::Page;
pub use parts::{Cell, Drawing, Gesture, Image, Paint, Point, Shows, Tile};
pub use rd_ui::icons::{AppIcon, Glyph};
pub use rd_ui::skin::{TextStyle, Tone};
pub use steps::Date;
pub use units::Units;
pub use words::Words;

pub(crate) use block::{Block, Chip, Group, Label, Typing};
pub(crate) use item::Accessory;
pub(crate) use tree::{Id, Node, Tree};
