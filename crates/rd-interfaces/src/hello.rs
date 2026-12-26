//! The `hello` interface.

use super::*;

pub const NAME: &str = "rustdroid.hello";

methods!("rustdroid.hello" version 1 {
    Greet = 0 (String) -> String;
});
