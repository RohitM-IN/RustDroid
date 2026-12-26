//! Sketch: a full screen drawing application. It is an installed package: the application
//! manager starts it, and the system bar takes the user home from it.

#[cfg(target_os = "linux")]
fn main() {
    let mut drawing = sketch::Drawing::default();
    loop {
        // Fails while the compositor is away; a new session creates a new window.
        let Err(error) = linux::session(&mut drawing);
        println!("[SKETCH] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sketch;

#[cfg(target_os = "linux")]
mod linux {
    use crate::sketch::{Action, Drawing, HEIGHT, PAPER, WIDTH, action_at, draw, draw_segment};
    use rd_interfaces::config;
    use rd_interfaces::window::{Event, Placement};
    use rd_service::connect;
    use rd_ui::theme::Theme;
    use rd_ui::{Canvas, Fonts, Ink, Window};
    use std::convert::Infallible;

    /// The system's theme, or the default if it cannot be asked.
    fn theme() -> Theme {
        let setting = connect(config::NAME)
            .and_then(|mut c| Ok(c.invoke::<config::Get>(&config::THEME.into())?));
        Theme::named(setting.ok().flatten().as_deref())
    }

    pub fn session(drawing: &mut Drawing) -> Result<Infallible, Box<dyn std::error::Error>> {
        let fonts = Fonts::load()?;
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        let mut ink = Ink::new(WIDTH, HEIGHT);
        let mut look = theme();
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: WIDTH,
            height: HEIGHT,
        })?;
        draw(&mut canvas, &mut ink, &fonts, &look, drawing);
        window.show(&canvas)?;
        println!("[SKETCH] opened");

        let mut drawing_stroke = false;
        loop {
            // All that arrived is applied before showing, so a slow frame cannot build a queue.
            let mut changed = false;
            for event in window.next_events()? {
                match event {
                    Event::Visible { visible, .. } => {
                        drawing_stroke = false;
                        println!("[SKETCH] visible: {visible}");
                        // It may have been changed in settings meanwhile.
                        let now = theme();
                        if !visible || now == look {
                            continue;
                        }
                        look = now;
                        draw(&mut canvas, &mut ink, &fonts, &look, drawing);
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: true,
                        ..
                    } if PAPER.contains(x, y) => {
                        drawing.begin((x, y));
                        drawing_stroke = true;
                        ink.clear();
                        draw_segment(&mut canvas, &mut ink, drawing);
                    }
                    Event::Motion { x, y, .. } if drawing_stroke => {
                        drawing.extend((x, y));
                        draw_segment(&mut canvas, &mut ink, drawing);
                    }
                    Event::Button { pressed: false, .. } if drawing_stroke => {
                        drawing_stroke = false;
                        println!("[SKETCH] strokes: {}", drawing.strokes.len());
                        continue;
                    }
                    Event::Button {
                        x,
                        y,
                        pressed: false,
                        ..
                    } => {
                        let Some(action) = action_at(x, y) else {
                            continue;
                        };
                        match action {
                            Action::Colour(colour) => drawing.colour = colour,
                            Action::Brush(brush) => drawing.brush = brush,
                            Action::Undo => {
                                drawing.strokes.pop();
                                println!("[SKETCH] strokes: {}", drawing.strokes.len());
                            }
                            Action::Clear => {
                                drawing.strokes.clear();
                                println!("[SKETCH] strokes: 0");
                            }
                        }
                        draw(&mut canvas, &mut ink, &fonts, &look, drawing);
                    }
                    _ => continue,
                }
                changed = true;
            }
            if changed {
                window.show(&canvas)?;
            }
        }
    }
}
