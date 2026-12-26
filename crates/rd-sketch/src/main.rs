//! Sketch: a full screen drawing application. It opens when the launcher asks.

#[cfg(target_os = "linux")]
fn main() {
    let mut requests = rd_ui::watch_open("sketch");
    let mut drawing = sketch::Drawing::default();
    // Loaded once: opening must not wait for it.
    let mut screen = None;
    loop {
        rd_ui::wait_open(&mut requests);
        // The drawing is kept when the window closes, for as long as the process runs.
        if let Err(error) = linux::session(&mut drawing, &mut screen) {
            println!("[SKETCH] failed: {error}");
        }
        // Requests made while it was already open are stale.
        let _ = requests.requested();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sketch;

#[cfg(target_os = "linux")]
mod linux {
    use crate::sketch::{Action, Drawing, HEIGHT, PAPER, WIDTH, action_at, draw, draw_segment};
    use rd_interfaces::window::{Event, Placement};
    use rd_ui::{Canvas, Fonts, Ink, Window};

    /// What is kept between openings.
    pub struct Screen {
        fonts: Fonts,
        canvas: Canvas,
        ink: Ink,
    }

    /// Runs until the Back button.
    pub fn session(
        drawing: &mut Drawing,
        kept: &mut Option<Screen>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Screen { fonts, canvas, ink } = match kept {
            Some(screen) => screen,
            none => none.insert(Screen {
                fonts: Fonts::load()?,
                canvas: Canvas::new(WIDTH, HEIGHT),
                ink: Ink::new(WIDTH, HEIGHT),
            }),
        };
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: WIDTH,
            height: HEIGHT,
        })?;
        draw(canvas, ink, fonts, drawing);
        window.show(canvas)?;
        println!("[SKETCH] opened");

        let mut drawing_stroke = false;
        loop {
            // All that arrived is applied before showing, so a slow frame cannot build a queue.
            let mut changed = false;
            for event in window.next_events()? {
                match event {
                    Event::Button {
                        x,
                        y,
                        pressed: true,
                        ..
                    } if PAPER.contains(x, y) => {
                        drawing.begin((x, y));
                        drawing_stroke = true;
                        ink.clear();
                        draw_segment(canvas, ink, drawing);
                    }
                    Event::Motion { x, y, .. } if drawing_stroke => {
                        drawing.extend((x, y));
                        draw_segment(canvas, ink, drawing);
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
                            Action::Back => {
                                window.close()?;
                                println!("[SKETCH] closed");
                                return Ok(());
                            }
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
                        draw(canvas, ink, fonts, drawing);
                    }
                    _ => continue,
                }
                changed = true;
            }
            if changed {
                window.show(canvas)?;
            }
        }
    }
}
