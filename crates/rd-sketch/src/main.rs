//! Sketch: a full screen drawing application. It is an installed package: the application
//! manager starts it, and the system bar takes the user home from it.

#[cfg(target_os = "linux")]
fn main() {
    let mut book = linux::Book::open();
    rd_ui::keep_running("SKETCH", || linux::session(&mut book))
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod sketch;

#[cfg(target_os = "linux")]
mod linux {
    use crate::sketch::{
        Action, Drawing, EXPORT, HEIGHT, NEW, PAPER, WIDTH, action_at, decode, draw, draw_gallery,
        draw_segment, encode, most_scroll, on_its_own, thumbnail,
    };
    use rd_interfaces::apps;
    use rd_interfaces::window::{Event, Placement};
    use rd_sdk::{Device, Picture, Storage};
    use rd_ui::theme::{self, Theme};
    use rd_ui::{Canvas, Fonts, Ink, Window};
    use std::convert::Infallible;

    /// The system's theme, or the default if it cannot be asked.
    fn chosen_theme() -> Theme {
        theme::current().unwrap_or(theme::DARK)
    }

    /// The drawings kept, each a file named by a number, and the one being worked on.
    pub struct Book {
        drawing: Drawing,
        number: u32,
        storage: Storage,
    }

    impl Book {
        /// The newest drawing, as it was left.
        pub fn open() -> Self {
            let mut book = Self {
                drawing: Drawing::default(),
                number: 1,
                storage: Device.storage(),
            };
            if let Some(&newest) = book.numbers().first() {
                book.take(newest);
            }
            book
        }

        /// The newest first.
        fn numbers(&self) -> Vec<u32> {
            let names = self.storage.names().unwrap_or_default();
            let mut numbers: Vec<u32> = names.iter().filter_map(|n| n.parse().ok()).collect();
            numbers.sort_unstable_by(|a, b| b.cmp(a));
            numbers
        }

        fn read(&self, number: u32) -> Vec<u8> {
            let found = self.storage.read(&number.to_string());
            found.ok().flatten().unwrap_or_default()
        }

        fn take(&mut self, number: u32) {
            self.number = number;
            self.drawing.show(decode(&self.read(number)));
        }

        fn another(&mut self) {
            self.number = self.numbers().first().map_or(1, |n| n + 1);
            self.drawing.show(Vec::new());
        }

        /// Copies the drawing to the shared folder, as a picture.
        fn export(&self) {
            let Some(shared) = Device.shared() else {
                return;
            };
            let picture = Picture::of(&on_its_own(&self.drawing.strokes), PAPER);
            let name = shared.unused(&format!("Drawing {}", self.number), "bmp");
            match shared.write(&name, &picture.encode()) {
                Ok(()) => println!("[SKETCH] exported {name}"),
                Err(error) => println!("[SKETCH] cannot export: {error}"),
            }
        }

        /// Keeps the drawing as it is now. An empty one is not kept.
        fn save(&self) {
            let name = self.number.to_string();
            let saved = if self.drawing.strokes.is_empty() {
                self.storage.remove(&name)
            } else {
                self.storage.write(&name, &encode(&self.drawing.strokes))
            };
            if let Err(error) = saved {
                println!("[SKETCH] cannot save: {error}");
            }
        }
    }

    /// The gallery while it is showing.
    struct Gallery {
        numbers: Vec<u32>,
        drawings: Vec<Vec<crate::sketch::Stroke>>,
        scroll: u32,
        /// Where the finger landed and was last, and whether it has become a drag.
        finger: Option<(i32, i32, bool)>,
    }

    /// The window and what is on it. The drawing outlives it, so that a new window shows the
    /// same picture.
    struct Page<'a> {
        book: &'a mut Book,
        gallery: Option<Gallery>,
        fonts: Fonts,
        canvas: Canvas,
        ink: Ink,
        theme: Theme,
        /// A finger is drawing.
        in_stroke: bool,
    }

    impl Page<'_> {
        fn redraw(&mut self) {
            if let Some(gallery) = &self.gallery {
                draw_gallery(
                    &mut self.canvas,
                    &mut self.ink,
                    &self.fonts,
                    &self.theme,
                    &gallery.drawings,
                    gallery.scroll,
                );
            } else {
                draw(
                    &mut self.canvas,
                    &mut self.ink,
                    &self.fonts,
                    &self.theme,
                    &self.book.drawing,
                );
            }
        }

        fn strokes_changed(&self) {
            self.book.save();
            println!("[SKETCH] strokes: {}", self.book.drawing.strokes.len());
        }

        /// One of the buttons under the paper.
        fn press(&mut self, action: Action) {
            let drawing = &mut self.book.drawing;
            match action {
                Action::Colour(colour) => {
                    drawing.colour = colour;
                    drawing.erasing = false;
                }
                Action::Brush(brush) => drawing.brush = brush,
                Action::Eraser => drawing.erasing = !drawing.erasing,
                Action::Undo => {
                    drawing.undo();
                    self.strokes_changed();
                }
                Action::Redo => {
                    drawing.redo();
                    self.strokes_changed();
                }
                Action::Clear => {
                    drawing.show(Vec::new());
                    self.strokes_changed();
                }
                Action::Gallery => self.open_gallery(),
            }
            self.redraw();
        }

        fn open_gallery(&mut self) {
            let numbers = self.book.numbers();
            let drawings = numbers
                .iter()
                .map(|&n| decode(&self.book.read(n)))
                .collect();
            println!("[SKETCH] gallery: {}", numbers.len());
            self.gallery = Some(Gallery {
                numbers,
                drawings,
                scroll: 0,
                finger: None,
            });
        }

        /// Scrolls the gallery, or chooses in it. Says whether the picture changed.
        fn browse(&mut self, event: Event) -> bool {
            let Some(gallery) = &mut self.gallery else {
                return false;
            };
            match event {
                Event::Button {
                    y, pressed: true, ..
                } => gallery.finger = Some((y, y, false)),
                Event::Motion { y, .. } => {
                    let Some((from, last, dragging)) = &mut gallery.finger else {
                        return false;
                    };
                    *dragging |= (y - *from).abs() > 16;
                    if *dragging {
                        let to = i64::from(gallery.scroll) + i64::from(*last - y);
                        let most = i64::from(most_scroll(gallery.numbers.len()));
                        gallery.scroll = to.clamp(0, most) as u32;
                        *last = y;
                        self.redraw();
                        return true;
                    }
                }
                Event::Button {
                    x,
                    y,
                    pressed: false,
                    ..
                } => {
                    let Some((.., false)) = gallery.finger.take() else {
                        return false;
                    };
                    let chosen = (0..gallery.numbers.len())
                        .find(|&i| thumbnail(i, gallery.scroll).is_some_and(|a| a.contains(x, y)));
                    if EXPORT.contains(x, y) && gallery.scroll == 0 {
                        self.book.export();
                        return false;
                    } else if NEW.contains(x, y) {
                        self.book.another();
                    } else if let Some(at) = chosen {
                        let number = gallery.numbers[at];
                        self.book.take(number);
                    } else {
                        return false;
                    }
                    self.gallery = None;
                    self.strokes_changed();
                    self.redraw();
                    return true;
                }
                _ => {}
            }
            false
        }

        /// The application came onto the screen or left it.
        fn visibility(&mut self, visible: bool) -> bool {
            self.in_stroke = false;
            println!("[SKETCH] visible: {visible}");
            visible && self.restyle()
        }

        /// Takes up the system's theme. Says whether it had changed.
        fn restyle(&mut self) -> bool {
            let now = chosen_theme();
            if now == self.theme {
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
                Event::Restyle { .. } => return self.restyle(),
                // From the gallery, back to the drawing.
                Event::Back { .. } => {
                    if self.gallery.take().is_none() {
                        let home = rd_service::connect(apps::NAME)
                            .and_then(|mut apps| Ok(apps.invoke::<apps::Home>(&())?));
                        if let Err(error) = home {
                            println!("[SKETCH] cannot go home: {error}");
                        }
                        return false;
                    }
                    self.redraw();
                }
                _ if self.gallery.is_some() => return self.browse(event),
                Event::Button {
                    x,
                    y,
                    pressed: true,
                    ..
                } if PAPER.contains(x, y) => {
                    self.book.drawing.begin((x, y));
                    self.in_stroke = true;
                    self.ink.clear();
                    draw_segment(&mut self.canvas, &mut self.ink, &self.book.drawing);
                }
                Event::Motion { x, y, .. } if self.in_stroke => {
                    self.book.drawing.extend((x, y));
                    draw_segment(&mut self.canvas, &mut self.ink, &self.book.drawing);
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

    pub fn session(book: &mut Book) -> Result<Infallible, Box<dyn std::error::Error>> {
        let mut page = Page {
            book,
            gallery: None,
            fonts: Fonts::load()?,
            canvas: Canvas::new(WIDTH, HEIGHT),
            ink: Ink::new(WIDTH, HEIGHT),
            theme: chosen_theme(),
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
