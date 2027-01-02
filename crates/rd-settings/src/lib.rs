//! The Settings application, apart from its window.
//!
//! Each section is a crate of its own (`rd-settings-network` and so on). This is what holds
//! them together:
//!
//! - [`sections`]: the list of them, the home page and the routes into them.
//! - `about`: the About phone page.
//! - [`search`]: finding a setting by name.
//! - [`view`]: a page, made with the design system.
//! - [`scroll`]: how a list keeps moving after a flick.

mod about;
mod erase;
mod reports;
mod setup;
pub use rd_ui::scroll;
pub mod search;
pub mod sections;
pub mod view;
