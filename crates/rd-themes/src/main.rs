//! Themes. Part of the system: the window always exists, and is on screen while the application
//! manager has it in the foreground.

// Only the unit tests use these outside Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod page;

#[cfg(target_os = "linux")]
fn main() {
    rd_ui::keep_running("THEMES", linux::session)
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::page::{self, HEIGHT};
    use rd_interfaces::window::{Event, Placement};
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, SCREEN, Window};
    use std::convert::Infallible;

    fn show(window: &mut Window, fonts: &Fonts, look: Theme) -> Result<(), rd_service::Error> {
        // Kept only while drawing: this program waits out of sight nearly all the time.
        let mut canvas = Canvas::new(SCREEN.0, HEIGHT);
        page::draw(&mut canvas, fonts, look);
        window.show(&canvas)
    }

    pub fn session() -> Result<Infallible, Box<dyn std::error::Error>> {
        let fonts = Fonts::load()?;
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: SCREEN.0,
            height: HEIGHT,
        })?;
        let mut look = theme::current()?;
        // Drawn before it is first opened, so that opening shows it at once.
        show(&mut window, &fonts, look)?;
        let mut pressed = None;
        loop {
            for event in window.next_events()? {
                match event {
                    Event::Visible { visible, .. } => {
                        pressed = None;
                        let state = if visible { "opened" } else { "closed" };
                        println!("[THEMES] {state}");
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: down,
                        ..
                    } => {
                        let under = page::choices(look)
                            .into_iter()
                            .find(|(area, _)| area.contains(x, y));
                        if down {
                            pressed = under;
                        } else if let Some((_, chosen)) = under.filter(|_| under == pressed) {
                            theme::choose(chosen)?;
                            println!("[THEMES] appearance = {}", chosen.value());
                        }
                    }
                    // The appearance changed, here or elsewhere.
                    Event::Restyle { .. } => {
                        look = theme::current()?;
                        show(&mut window, &fonts, look)?;
                    }
                    _ => {}
                }
            }
        }
    }
}
