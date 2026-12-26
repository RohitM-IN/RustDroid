//! The `config` interface.

use super::*;

pub const NAME: &str = "rustdroid.config";

/// `dark` or `light`. The one setting applications may read, so that they can match.
pub const THEME: &str = "ui.theme";

methods!("rustdroid.config" version 1 {
    Get = 0 (String) -> Option<String>;
    Set = 1 ((String, String)) -> ();
});
