//! "Share with" and "Open with": the sheet the system puts over an application that has text or
//! a file to hand on. The application only asks; the user chooses who gets it.

use crate::Screen;
use crate::design::{Hit, Layout, Page, Ruler, Tone, menu};
use rd_interfaces::apps::{self, App};
use rd_service::{Error, connect};
use rd_ui::skin::Look;
use std::fs::File;
use std::os::fd::AsFd;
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
                Handed::File(ref path) => {
                    let name = path.rsplit('/').next().unwrap_or_default();
                    apps.invoke::<apps::FileTargets>(&name.to_owned())?
                }
            })
        });
        let mut targets = found
            .inspect_err(|e| println!("[APP] cannot share: {e}"))
            .ok()?;
        targets.truncate(MOST);
        Some(Self { what, targets })
    }

    /// The list of what can take it: each choice by its place, `None` for cancel.
    fn page(&self) -> Page<Option<usize>> {
        let name = match self.what {
            Handed::Text(_) => "Share with",
            Handed::File(_) => "Open with",
        };
        let mut sheet = menu(name, ("Cancel", None));
        if self.targets.is_empty() {
            sheet = sheet.text("No app can take this");
        }
        for (at, app) in self.targets.iter().enumerate() {
            sheet = sheet.choice(app.name.as_str(), Some(at), Tone::Quiet);
        }
        Page::new("").dialog(Some(sheet))
    }

    /// Runs `with` on the sheet laid out as it is drawn, so that touch agrees.
    fn laid<T>(&self, with: impl FnOnce(&Layout<'_, Option<usize>>) -> T) -> T {
        let page = self.page();
        let fonts = crate::fonts();
        let ruler = Ruler {
            fonts: &fonts,
            look: Look::default(),
        };
        with(&Layout::new(&page, &ruler, crate::area(), 0, 0))
    }

    pub(crate) fn draw(&self, screen: &mut Screen) {
        self.laid(|layout| layout.draw_dialog(screen, false));
    }

    /// Acts on a tap. `true` once the sheet is finished with.
    pub(crate) fn tap(&self, x: i32, y: i32) -> bool {
        match self.laid(|layout| layout.tapped(x, y)) {
            Some(Hit::Message(chosen)) => {
                if let Some(Err(error)) = chosen.map(|at| self.send(at)) {
                    println!("[APP] cannot share: {error}");
                }
                true
            }
            // On the sheet, choosing nothing.
            Some(Hit::Focus(_) | Hit::Menu) | None => false,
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
                // Sent with the call, for one that cannot read it where it is.
                let file = File::open(path)?;
                let args = (app.id.clone(), path.clone());
                apps.invoke_with_files::<apps::OpenFile>(&args, &[file.as_fd()])?;
            }
        }
        Ok(())
    }
}
