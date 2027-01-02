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

/// The ending of a file's name, if it has one.
fn ending(name: &str) -> Option<&str> {
    let ending = name.rsplit_once('.')?.1;
    (1..=16).contains(&ending.len()).then_some(ending)
}

pub(crate) fn ask(what: Handed) {
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(what);
}

/// The sheet while it is up.
pub(crate) struct Sheet {
    what: Handed,
    targets: Vec<App>,
    /// The one chosen is to be used for such files from now on.
    always: bool,
}

/// What can be tapped on the sheet.
#[derive(Clone, Copy)]
enum Pick {
    Cancel,
    App(usize),
    Always,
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
        let sheet = Self {
            what,
            targets,
            always: false,
        };
        // No sheet for a file the user has said what to open with.
        if let Some(at) = sheet.chosen_before() {
            if let Err(error) = sheet.send(at) {
                println!("[APP] cannot share: {error}");
            }
            return None;
        }
        Some(sheet)
    }

    /// The file's name, if it is a file with an ending, by which a choice can be kept.
    fn name_to_keep(&self) -> Option<&str> {
        match &self.what {
            Handed::File(path) => path.rsplit('/').next().filter(|n| ending(n).is_some()),
            Handed::Text(_) => None,
        }
    }

    fn chosen_before(&self) -> Option<usize> {
        let name = self.name_to_keep()?.to_owned();
        let to = connect(apps::NAME)
            .and_then(|mut apps| Ok(apps.invoke::<apps::DefaultFor>(&name)?))
            .ok()??;
        self.targets.iter().position(|app| app.id == to)
    }

    /// The list of what can take it.
    fn page(&self) -> Page<Pick> {
        let name = match self.what {
            Handed::Text(_) => "Share with",
            Handed::File(_) => "Open with",
        };
        let mut sheet = menu(name, ("Cancel", Pick::Cancel));
        if self.targets.is_empty() {
            sheet = sheet.text("No app can take this");
        }
        for (at, app) in self.targets.iter().enumerate() {
            sheet = sheet.choice(app.name.as_str(), Pick::App(at), Tone::Quiet);
        }
        let ending = self.name_to_keep().and_then(ending);
        if let Some(ending) = ending.filter(|_| !self.targets.is_empty()) {
            let (yes, tone) = if self.always {
                ("yes", Tone::Usual)
            } else {
                ("no", Tone::Quiet)
            };
            let label = format!("Always for .{ending} files: {yes}");
            sheet = sheet.choice(label, Pick::Always, tone);
        }
        Page::new("").dialog(Some(sheet))
    }

    /// Runs `with` on the sheet laid out as it is drawn, so that touch agrees.
    fn laid<T>(&self, with: impl FnOnce(&Layout<'_, Pick>) -> T) -> T {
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
    pub(crate) fn tap(&mut self, x: i32, y: i32) -> bool {
        match self.laid(|layout| layout.tapped(x, y)) {
            Some(Hit::Message(Pick::Always)) => {
                self.always = !self.always;
                false
            }
            Some(Hit::Message(Pick::Cancel)) => true,
            Some(Hit::Message(Pick::App(at))) => {
                self.keep(at);
                if let Err(error) = self.send(at) {
                    println!("[APP] cannot share: {error}");
                }
                true
            }
            // On the sheet, choosing nothing.
            Some(Hit::Focus(_) | Hit::Menu) | None => false,
        }
    }

    /// Keeps the choice, while still on screen, which the system asks for.
    fn keep(&self, at: usize) {
        let Some((app, name)) = self.targets.get(at).zip(self.name_to_keep()) else {
            return;
        };
        if !self.always {
            return;
        }
        let args = (app.id.clone(), name.to_owned());
        let kept =
            connect(apps::NAME).and_then(|mut apps| Ok(apps.invoke::<apps::SetDefault>(&args)?));
        if let Err(error) = kept {
            println!("[APP] cannot keep the choice: {error}");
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
