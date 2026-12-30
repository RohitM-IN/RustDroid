//! What [`Device::thumbnail`](crate::Device::thumbnail) gives.

use crate::Picture;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thumbnail {
    Made(Picture),
    /// The file has none: there is no use in reading it for one.
    None,
    /// The library cannot say: it does not hold the file, or cannot be reached.
    Unknown,
}

impl Thumbnail {
    /// The thumbnail, if there is one to be had.
    pub fn picture(self) -> Option<Picture> {
        match self {
            Self::Made(picture) => Some(picture),
            Self::None | Self::Unknown => None,
        }
    }
}
