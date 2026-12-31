//! What choosing does.

use crate::page::{self, Message};
use rd_launcher::motion::Motion;
use rd_launcher::ribbon::Art;
use rd_launcher::{data, layout};
use rd_sdk::design::{App, Page};
use rd_sdk::{Canvas, Device, Rect, sized, sizedf};
use rd_ui::screen_size;
use rd_ui::theme::{self, Theme};
use std::rc::Rc;

/// The home screen as it would be in a look, at full size.
fn home(look: Theme) -> Result<Canvas, rd_service::Error> {
    let fonts = rd_sdk::fonts();
    let mut found = data::read()?;
    found.theme = look;
    let mut motion = Motion::new();
    motion.pages = layout::pages(found.apps.len());
    let art = Art::new(&fonts, found);
    let mut canvas = Canvas::new(screen_size().0, screen_size().1);
    art.compose(&mut canvas, &motion, 1.0, None);
    // The Home bar, which belongs to another program.
    let pill = Rect::new(
        rd_sdk::across(250),
        screen_size().1 - sized(42),
        sized(220),
        sized(12),
    );
    canvas.round(pill, sizedf(6.0), look.text, 255);
    Ok(canvas)
}

#[derive(Clone)]
pub struct Themes {
    /// What is in force.
    now: Theme,
    /// What is being looked at, and the home screen it would give.
    preview: Option<(Theme, Rc<Canvas>)>,
}

impl Default for Themes {
    fn default() -> Self {
        Self {
            now: theme::DARK,
            preview: None,
        }
    }
}

impl PartialEq for Themes {
    fn eq(&self, other: &Self) -> bool {
        let looked = |themes: &Self| themes.preview.as_ref().map(|(look, _)| *look);
        self.now == other.now && looked(self) == looked(other)
    }
}

impl Themes {
    fn read_theme(&mut self) {
        if let Ok(now) = theme::current() {
            self.now = now;
        }
    }
}

impl App for Themes {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        match &self.preview {
            Some((look, home)) => page::preview(*look, home.clone()),
            None => page::choosing(self.now),
        }
    }

    fn start(&mut self, _device: &mut Device) {
        self.read_theme();
    }

    fn update(&mut self, message: Message, _device: &mut Device) {
        match message {
            Message::Preview(look) => match home(look) {
                Ok(home) => {
                    self.preview = Some((look, Rc::new(home)));
                    println!("[THEMES] preview = {}", look.value());
                }
                Err(error) => println!("[THEMES] cannot preview: {error}"),
            },
            Message::Cancel => {
                self.preview = None;
                println!("[THEMES] preview closed");
            }
            Message::Apply => {
                let Some((look, _)) = self.preview.take() else {
                    return;
                };
                match theme::choose(look) {
                    Ok(()) => {
                        self.now = look;
                        println!("[THEMES] appearance = {}", look.value());
                    }
                    Err(error) => println!("[THEMES] cannot apply: {error}"),
                }
            }
        }
    }

    /// It may have been changed elsewhere.
    fn tick(&mut self, _device: &mut Device) {
        self.read_theme();
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        // Left, it opens at the choices next time.
        if !visible {
            self.preview = None;
        }
        let state = if visible { "opened" } else { "closed" };
        println!("[THEMES] {state}");
    }
}
