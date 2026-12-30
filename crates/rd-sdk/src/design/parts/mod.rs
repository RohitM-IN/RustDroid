//! The larger parts: pictures, grids of buttons, long lists and what is drawn by hand.

/// `Clone` and `Debug` for a part that holds functions, whatever its message is.
macro_rules! by_hand {
    ($type:ident { $($field:ident),* }) => {
        impl<M> Clone for $type<M> {
            fn clone(&self) -> Self {
                Self { $($field: self.$field.clone()),* }
            }
        }

        impl<M> std::fmt::Debug for $type<M> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(stringify!($type))
            }
        }
    };
}

mod drawing;
mod grid;
mod image;
mod lists;
mod viewer;

pub use drawing::{Drawing, Paint, Point};
pub(crate) use grid::Face;
pub use grid::{Cell, Grid};
pub use image::Image;
pub use lists::{Rows, Shows, Tile, Tiles};
pub use viewer::{Gesture, Viewer};
