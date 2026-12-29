//! The drawn blocks an application keeps between frames.

use crate::design::Cache;
use std::cell::RefCell;
use std::rc::Rc;

/// Pictures kept from one frame to the next. They are no part of the application's state, so they
/// never make two states differ.
#[derive(Clone, Default)]
pub(super) struct Pictures(pub(super) Rc<RefCell<Cache>>);

impl PartialEq for Pictures {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
