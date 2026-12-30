//! A picture as a part of a page.

use crate::Picture;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A picture to show. Two are the same if they are the same one, not merely alike.
#[derive(Clone)]
pub struct Image(pub(crate) Rc<Picture>);

impl Image {
    pub fn new(picture: Picture) -> Self {
        Self(Rc::new(picture))
    }
}

impl From<Rc<Picture>> for Image {
    fn from(picture: Rc<Picture>) -> Self {
        Self(picture)
    }
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Image {}

impl Hash for Image {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Image")
    }
}
