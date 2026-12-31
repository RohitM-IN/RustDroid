//! Drawing for system applications: shapes, text, colours and hit testing.

mod canvas;
mod font;
pub mod icons;
pub mod keyboard;
pub mod look;
pub mod notices;
pub mod quick;
mod rect;
pub mod scroll;
pub mod sheet;
pub mod skin;
pub mod theme;
pub mod time;
#[cfg(target_os = "linux")]
mod window;

pub use canvas::Ink;
pub use canvas::Sprite;
pub use canvas::{Canvas, changes};
pub use font::{Font, Fonts, Typeface, centred};
pub use rect::Rect;
#[cfg(target_os = "linux")]
pub use window::Window;

/// Runs a program's time on screen for ever. A session ends when the compositor or another
/// service it needs goes away; the next one opens a new window. `tag` names the program in logs.
pub fn keep_running<E: std::fmt::Display>(
    tag: &str,
    mut session: impl FnMut() -> Result<std::convert::Infallible, E>,
) -> ! {
    // Soon at first, as at boot what is missing is about to appear; then once a second.
    const SOONEST: std::time::Duration = std::time::Duration::from_millis(50);
    const LATEST: std::time::Duration = std::time::Duration::from_secs(1);
    let mut wait = SOONEST;
    loop {
        let began = std::time::Instant::now();
        let Err(error) = session();
        if began.elapsed() > LATEST {
            wait = SOONEST;
        }
        if wait == LATEST {
            println!("[{tag}] waiting: {error}");
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(LATEST);
    }
}

/// Hand-drawn screens are of a width of 720 at two pixels to a unit, kept in the middle of a
/// wider screen. This is a place across such a screen, on this device.
pub fn across(x: u32) -> u32 {
    screen_size()
        .0
        .saturating_sub(rd_interfaces::device::sized(720))
        / 2
        + rd_interfaces::device::sized(x)
}

/// An area of such a screen, on this device.
pub fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    use rd_interfaces::device::sized;
    Rect::new(across(x), sized(y), sized(width), sized(height))
}

/// The screen of this device, in pixels, as its profile says.
pub fn screen_size() -> (u32, u32) {
    let profile = rd_interfaces::device::profile();
    (profile.width, profile.height)
}
