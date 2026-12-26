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
    use rd_interfaces::apps;
    use rd_interfaces::window::{Event, Placement};
    use rd_launcher::motion::Motion;
    use rd_launcher::ribbon::Art;
    use rd_launcher::{data, layout};
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, Rect, SCREEN, Window};
    use std::convert::Infallible;

    /// The home screen as it would be in a look, at full size.
    fn home(fonts: &Fonts, look: Theme) -> Result<Canvas, rd_service::Error> {
        let mut found = data::read()?;
        found.theme = look;
        let mut motion = Motion::new();
        motion.pages = layout::pages(found.apps.len());
        let art = Art::new(fonts, found);
        let mut canvas = Canvas::new(SCREEN.0, SCREEN.1);
        art.compose(&mut canvas, &motion, 1.0, None);
        // The Home bar, which belongs to another program.
        let pill = Rect::new(250, SCREEN.1 - 42, 220, 12);
        canvas.round(pill, 6.0, look.text, 255);
        Ok(canvas)
    }

    /// The choices, or the preview of one.
    fn show(
        window: &mut Window,
        fonts: &Fonts,
        now: Theme,
        preview: Option<Theme>,
    ) -> Result<(), rd_service::Error> {
        // Kept only while drawing: this program waits out of sight nearly all the time.
        let mut canvas = Canvas::new(SCREEN.0, HEIGHT);
        match preview {
            Some(look) => page::draw_preview(&mut canvas, fonts, look, &home(fonts, look)?),
            None => page::draw(&mut canvas, fonts, now),
        }
        window.show(&canvas)
    }

    /// What is under a finger: a look to preview, or on a preview one of its buttons.
    #[derive(Clone, Copy, PartialEq)]
    enum Under {
        Choice(Theme),
        Apply(Theme),
        Cancel,
    }

    fn under(now: Theme, preview: Option<Theme>, x: i32, y: i32) -> Option<Under> {
        match preview {
            Some(look) if page::APPLY.contains(x, y) => Some(Under::Apply(look)),
            Some(_) => page::CANCEL.contains(x, y).then_some(Under::Cancel),
            None => page::choices(now)
                .into_iter()
                .find(|(area, _)| area.contains(x, y))
                .map(|(_, look)| Under::Choice(look)),
        }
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
        let mut preview = None;
        // Drawn before it is first opened, so that opening shows it at once.
        show(&mut window, &fonts, look, preview)?;
        let mut pressed = None;
        loop {
            for event in window.next_events()? {
                match event {
                    Event::Visible { visible, .. } => {
                        pressed = None;
                        if !visible && preview.take().is_some() {
                            show(&mut window, &fonts, look, preview)?;
                        }
                        let state = if visible { "opened" } else { "closed" };
                        println!("[THEMES] {state}");
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: down,
                        ..
                    } => {
                        let found = under(look, preview, x, y);
                        if down {
                            pressed = found;
                            continue;
                        }
                        match found.filter(|_| found == pressed) {
                            Some(Under::Choice(chosen)) => {
                                preview = Some(chosen);
                                show(&mut window, &fonts, look, preview)?;
                                println!("[THEMES] preview = {}", chosen.value());
                            }
                            Some(Under::Apply(chosen)) => {
                                preview = None;
                                theme::choose(chosen)?;
                                look = chosen;
                                show(&mut window, &fonts, look, preview)?;
                                println!("[THEMES] appearance = {}", chosen.value());
                            }
                            Some(Under::Cancel) => {
                                preview = None;
                                show(&mut window, &fonts, look, preview)?;
                                println!("[THEMES] preview closed");
                            }
                            None => {}
                        }
                    }
                    // The preview closes first; from the choices, home.
                    Event::Back { .. } => {
                        if preview.take().is_some() {
                            show(&mut window, &fonts, look, preview)?;
                            println!("[THEMES] preview closed");
                        } else {
                            rd_service::connect(apps::NAME)?.invoke::<apps::Home>(&())?;
                        }
                    }
                    // The appearance changed, here or elsewhere.
                    Event::Restyle { .. } => {
                        look = theme::current()?;
                        show(&mut window, &fonts, look, preview)?;
                    }
                    _ => {}
                }
            }
        }
    }
}
