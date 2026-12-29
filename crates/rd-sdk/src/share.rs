//! "Share with": the sheet the system puts over an application that has text to hand on. The
//! application only calls [`crate::Device::share`]; the user chooses who gets it.

use crate::ui::{Align, View, button, column, label, space, strong};
use crate::{Rect, Screen};
use rd_interfaces::apps::{self, App};
use rd_service::{Error, connect};
use std::sync::{Mutex, PoisonError};

/// Text an application has asked to share, until the sheet is put up for it.
static ASKED: Mutex<Option<String>> = Mutex::new(None);

const ROW: u32 = 88;
const GAP: u32 = 12;
/// The most applications there is room to list.
const MOST: usize = 8;

pub(crate) fn ask(text: &str) {
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(text.into());
}

/// The sheet while it is up.
pub(crate) struct Sheet {
    text: String,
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
        let text = ASKED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        let found =
            connect(apps::NAME).and_then(|mut apps| Ok(apps.invoke::<apps::TextTargets>(&())?));
        let mut targets = found
            .inspect_err(|e| println!("[APP] cannot share: {e}"))
            .ok()?;
        targets.truncate(MOST);
        Some(Self { text, targets })
    }

    fn rows(&self) -> u32 {
        self.targets.len().max(1) as u32
    }

    /// Along the bottom of the screen.
    fn view(&self) -> View<Choice> {
        let mut parts = vec![strong("Share with", 36.0).height(64)];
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
        let args = (app.id.clone(), self.text.clone());
        connect(apps::NAME)?.invoke::<apps::SendText>(&args)?;
        Ok(())
    }
}
