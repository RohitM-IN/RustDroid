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

    /// The window and what is on it. The drawing outlives it, so that a new window shows the
    /// same picture.
    struct Page<'a> {
        drawing: &'a mut Drawing,
        fonts: Fonts,
        canvas: Canvas,
        ink: Ink,
        theme: Theme,
        /// A finger is drawing.
        in_stroke: bool,
    }

    impl Page<'_> {
        fn redraw(&mut self) {
            draw(
                &mut self.canvas,
                &mut self.ink,
                &self.fonts,
                &self.theme,
                self.drawing,
            );
        }

        fn strokes_changed(&self) {
            println!("[SKETCH] strokes: {}", self.drawing.strokes.len());
        }

        /// One of the buttons under the paper.
        fn press(&mut self, action: Action) {
            match action {
                Action::Colour(colour) => self.drawing.colour = colour,
                Action::Brush(brush) => self.drawing.brush = brush,
                Action::Undo => {
                    self.drawing.strokes.pop();
                    self.strokes_changed();
                }
                Action::Clear => {
                    self.drawing.strokes.clear();
                    self.strokes_changed();
                }
            }
            self.redraw();
        }

        /// The application came onto the screen or left it.
        fn visibility(&mut self, visible: bool) -> bool {
            self.in_stroke = false;
            println!("[SKETCH] visible: {visible}");
            // The theme may have been changed in settings meanwhile.
            let now = theme();
            if !visible || now == self.theme {
                return false;
            }
            self.theme = now;
            self.redraw();
            true
        }

        /// Acts on an event, and says whether the picture changed.
        fn handle(&mut self, event: Event) -> bool {
            match event {
                Event::Visible { visible, .. } => return self.visibility(visible),
                Event::Button {
                    x,
                    y,
                    pressed: true,
                    ..
                } if PAPER.contains(x, y) => {
                    self.drawing.begin((x, y));
                    self.in_stroke = true;
                    self.ink.clear();
                    draw_segment(&mut self.canvas, &mut self.ink, self.drawing);
                }
                Event::Motion { x, y, .. } if self.in_stroke => {
                    self.drawing.extend((x, y));
                    draw_segment(&mut self.canvas, &mut self.ink, self.drawing);
                }
                Event::Button { pressed: false, .. } if self.in_stroke => {
                    self.in_stroke = false;
                    self.strokes_changed();
                    return false;
                }
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => {
                    let Some(action) = action_at(x, y) else {
                        return false;
                    };
                    self.press(action);
                }
                _ => return false,
            }
            true
        }
    }

    pub fn session(drawing: &mut Drawing) -> Result<Infallible, Box<dyn std::error::Error>> {
        let mut page = Page {
            drawing,
            fonts: Fonts::load()?,
            canvas: Canvas::new(WIDTH, HEIGHT),
            ink: Ink::new(WIDTH, HEIGHT),
            theme: theme(),
            in_stroke: false,
        };
        let mut window = Window::open(Placement {
            x: 0,
            y: 0,
            width: WIDTH,
            height: HEIGHT,
        })?;
        page.redraw();
        window.show(&page.canvas)?;
        println!("[SKETCH] opened");

        loop {
            // All that arrived is applied before showing, so a slow frame cannot build a queue.
            let mut changed = false;
            for event in window.next_events()? {
                changed |= page.handle(event);
            }
            if changed {
                window.show(&page.canvas)?;
            }
        }
    }
}
