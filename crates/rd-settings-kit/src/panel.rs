//! A page, and a section's row on the home page.

use crate::{Action, Icon, Row, Section};
use rd_sdk::design::Page;

pub type Error = Box<dyn std::error::Error>;

/// What happens to a page after it has done something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    /// It has nothing left to show.
    Leave,
}

pub trait Panel {
    fn title(&self) -> String;

    /// Reads what the page shows. Called before it is shown, and again after a change.
    fn load(&mut self) -> Result<(), Error> {
        Ok(())
    }

    /// What the page lists, group by group.
    fn sections(&self) -> Vec<Section>;

    /// The page written with the design system, which then draws it and answers touches. Its
    /// messages are what to do, `None` going back. [`Panel::sections`] is still what search
    /// looks through.
    fn designed(&self) -> Option<Page<Option<Action>>> {
        None
    }

    /// Does what a row asked for with [`crate::Action::Do`].
    fn act(&mut self, _command: &str) -> Result<Outcome, Error> {
        Ok(Outcome::Stay)
    }

    /// What to ask for, if the page takes a password typed on the keyboard.
    fn prompt(&self) -> Option<&'static str> {
        None
    }

    /// Takes what was typed for [`Panel::prompt`].
    fn enter(&mut self, _text: &str) -> Result<Outcome, Error> {
        Ok(Outcome::Stay)
    }

    /// Whether search should look through this page. Not for a list of choices.
    fn searchable(&self) -> bool {
        true
    }
}

/// A section's row on the home page.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub title: &'static str,
    pub icon: Icon,
    /// The first part of the routes that lead into the section.
    pub route: &'static str,
    /// Other words someone may search for.
    pub keywords: &'static str,
}

impl Entry {
    pub fn row(&self, summary: impl Into<String>) -> Row {
        Row::new(self.title, summary)
            .icon(self.icon)
            .found_by(self.keywords)
            .opens(self.route)
    }
}

/// "1 app", "2 apps".
pub fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
