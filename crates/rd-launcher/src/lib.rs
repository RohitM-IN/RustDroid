//! How the home screen is laid out and drawn. The launcher shows it; Themes draws it small, to
//! show what a look would give before it is applied.

#[cfg(target_os = "linux")]
pub mod data;
pub mod layout;
pub mod menu;
pub mod motion;
pub mod ribbon;
mod styles;
