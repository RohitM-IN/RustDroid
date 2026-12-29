//! The drawing window and what fingers do in it.

mod book;
mod gallery;

use crate::sketch::{Action, action_at, draw, draw_gallery, draw_segment, paper};
pub use book::Book;
use gallery::Gallery;
use rd_interfaces::apps;
use rd_interfaces::window::{Event, Placement};
use rd_ui::theme::{self, Theme};
use rd_ui::{Canvas, Fonts, Ink, Window};
use std::convert::Infallible;

/// The system's theme, or the default if it cannot be asked.
fn chosen_theme() -> Theme {
    theme::current().unwrap_or(theme::DARK)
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
            } if paper().contains(x, y) => {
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
    let (width, height) = rd_ui::screen_size();
    let mut page = Page {
        book,
        gallery: None,
        fonts: Fonts::load()?,
        canvas: Canvas::new(width, height),
        ink: Ink::new(width, height),
        theme: chosen_theme(),
        in_stroke: false,
    };
    let mut window = Window::open(Placement {
        x: 0,
        y: 0,
        width,
        height,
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
