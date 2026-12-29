//! How Files looks, and where on the screen its parts are.

use crate::{At, Files};
use rd_sdk::Screen;

mod home;
mod layout;
mod list;
mod opened;
mod overlay;
mod paint;
mod storage;

use home::*;
pub use layout::*;
use list::*;
use opened::*;
pub use overlay::*;
use paint::*;
use storage::*;

pub fn draw(files: &Files, screen: &mut Screen<'_>) {
    match &files.open {
        Some(open) => opened(files, screen, open),
        None if files.at == At::Home => home(files, screen),
        None if files.at == At::Storage => storage(files, screen),
        None => {
            toolbar(files, screen);
            entries(files, screen);
            footer(files, screen);
        }
    }
    toast(files, screen);
    if let Some(dialog) = &files.dialog {
        screen.show(&self::dialog(dialog, files.typing));
    }
    if files.job.is_some() {
        screen.show(&job(files));
    }
}
