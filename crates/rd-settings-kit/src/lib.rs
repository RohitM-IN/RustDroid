//! What a section of Settings is. Each section is a crate that offers:
//!
//! - `ENTRY`: its row on the home page;
//! - `summary()`: the line under that row;
//! - `open(rest)`: the page for a route, such as `apps` or `apps/com.example.a`.
//!
//! A page is a [`Panel`]. It is created when opened and dropped when left, so a section that is
//! not on screen reads nothing and holds nothing.

mod model;
mod panel;

pub use model::{Action, Control, Icon, Row, Section, group};
pub use panel::{Entry, Error, Outcome, Panel, count};
