//! The fonts an application lays out with, loaded once.

use crate::Fonts;
use std::cell::OnceCell;
use std::rc::Rc;

thread_local! {
    static FONTS: OnceCell<Rc<Fonts>> = const { OnceCell::new() };
}

/// The system's fonts. An application that could not load them would have nothing to show, so
/// this ends it.
pub fn fonts() -> Rc<Fonts> {
    FONTS.with(|fonts| {
        Rc::clone(fonts.get_or_init(|| {
            Rc::new(Fonts::load().unwrap_or_else(|error| panic!("no fonts: {error}")))
        }))
    })
}
