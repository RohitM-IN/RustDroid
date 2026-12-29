//! "Share with" and "Open with": the sheet the system puts over an application that has text or
//! a file to hand on. The application only asks; the user chooses who gets it.

use crate::ui::{Align, View, button, column, label, space, strong};
use crate::{Rect, Screen};
use rd_interfaces::apps::{self, App};
use rd_service::{Error, connect};
use std::sync::{Mutex, PoisonError};

/// What is being handed on.
#[derive(Clone)]
pub(crate) enum Handed {
    Text(String),
    /// A shared file, by its path.
    File(String),
}

/// What an application has asked to hand on, until the sheet is put up for it.
static ASKED: Mutex<Option<Handed>> = Mutex::new(None);

const ROW: u32 = 88;
const GAP: u32 = 12;
/// The most applications there is room to list.
const MOST: usize = 8;

pub(crate) fn ask(what: Handed) {
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(what);
}

/// The sheet while it is up.
pub(crate) struct Sheet {
    what: Handed,
    targets: Vec<App>,
}

#[derive(Clone, Copy)]
enum Choice {
    To(usize),
    /// A tap on the sheet that chooses nothing.
    Stay,
}

impl Sheet {
    /// The sheet for what was asked for since last looked, if anything was.
    pub(crate) fn asked() -> Option<Self> {
        let what = ASKED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        let found = connect(apps::NAME).and_then(|mut apps| {
            Ok(match what {
                Handed::Text(_) => apps.invoke::<apps::TextTargets>(&())?,
                Handed::File(_) => apps.invoke::<apps::FileTargets>(&())?,
            })
        });
        let mut targets = found
            .inspect_err(|e| println!("[APP] cannot share: {e}"))
            .ok()?;
        targets.truncate(MOST);
        Some(Self { what, targets })
    }

    fn rows(&self) -> u32 {
        self.targets.len().max(1) as u32
    }

    /// Along the bottom of the screen.
    fn view(&self) -> View<Choice> {
        let name = match self.what {
            Handed::Text(_) => "Share with",
            Handed::File(_) => "Open with",
        };
        let mut parts = vec![strong(name, 36.0).height(64)];
        if self.targets.is_empty() {
            parts.push(label("No app can take this", 30.0).align(Align::Middle));
        }
        for (at, app) in self.targets.iter().enumerate() {
            parts.push(button(app.name.as_str()).tap(Choice::To(at)).height(ROW));
            parts.push(space().height(GAP));
        }
        let height = 64 + self.rows() * (ROW + GAP) + 64;
        let sheet = column(parts)
            .pad(32, 32)
            .card()
            .tap(Choice::Stay)
            .height(height);
        column(vec![space(), sheet]).pad(24, 24)
    }

    pub(crate) fn draw(&self, screen: &mut Screen) {
        let height = 64 + self.rows() * (ROW + GAP) + 64;
        let area = crate::area();
        let card = Rect::new(
            24,
            area.height.saturating_sub(height + 24),
            area.width.saturating_sub(48),
            height,
        );
        screen.canvas.veil(card, 36.0, 140);
        // Solid beneath the card, so that the application does not show through it.
        screen.canvas.round(card, 36.0, screen.theme.bottom, 255);
        screen.show(&self.view());
    }

    /// Acts on a tap. `true` once the sheet is finished with.
    pub(crate) fn tap(&self, x: i32, y: i32) -> bool {
        match self.view().tapped(crate::area(), x, y) {
            Some(Choice::To(at)) => {
                if let Err(error) = self.send(at) {
                    println!("[APP] cannot share: {error}");
                }
                true
            }
            Some(Choice::Stay) => false,
            // Outside the sheet.
            None => true,
        }
    }

    fn send(&self, at: usize) -> Result<(), Error> {
        let Some(app) = self.targets.get(at) else {
            return Ok(());
        };
        let mut apps = connect(apps::NAME)?;
        match &self.what {
            Handed::Text(text) => {
                apps.invoke::<apps::SendText>(&(app.id.clone(), text.clone()))?;
            }
            Handed::File(path) => {
                apps.invoke::<apps::OpenFile>(&(app.id.clone(), path.clone()))?;
            }
        }
        Ok(())
    }
}
