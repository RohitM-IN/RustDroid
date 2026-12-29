//! The toolkit: a screen is described as a tree of rows, columns, lists and controls, each
//! carrying the message to give when it is tapped. One tree both draws the screen and says what
//! was tapped, so an application needs no coordinates.
//!
//! ```ignore
//! fn view(&self) -> View<Msg> {
//!     column(vec![title("Tally"), button("Add one").tap(Msg::Add).height(120)]).pad(36, 0)
//! }
//! fn draw(&self, screen: &mut Screen) {
//!     screen.show(&self.view());
//! }
//! fn tap(&mut self, x: i32, y: i32, _device: &mut Device) {
//!     if let Some(Msg::Add) = self.view().tapped(rd_sdk::area(), x, y) {
//!         self.count += 1;
//!     }
//! }
//! ```
//!
//! What is where:
//!
//! - `view`: what a part is, and what can be said about it.
//! - `containers`: rows, columns, lists and grids.
//! - `controls`: text, buttons, fields, sliders.
//! - `layout`: where each part goes in the room there is.
//! - `draw`: puts each part on the screen.
//! - `widgets`: the slider, for applications that draw for themselves.
//!
//! Nothing here fixes a colour, a size of text or a corner: those are the theme's and its
//! look's, so that a new one changes every application at once. See [`rd_ui::skin`].

mod containers;
mod controls;
mod draw;
mod layout;
mod view;
mod widgets;

pub use containers::{column, grid, list, most_scroll, row, space, tiles};
pub use controls::{button, editor, field, key, label, picture, progress, slider, strong, title};
pub use rd_ui::skin::{TextStyle, Tone};
pub use view::{Align, View};
pub use widgets::{along, slider_on};

use self::view::{Backing, Kind, Length};
