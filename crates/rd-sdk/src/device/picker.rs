//! "Open" and "Save to": the user chooses one file, or a place for one, and only that is
//! passed between the application and the shared files. No permission and no setting in the
//! manifest is needed.

use super::Device;
use crate::Chosen;
use rd_interfaces::picker::{self, Choice};
use rd_service::{Error, connect};
use std::fs::{self, File};
use std::io;
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// The copy of the file last opened, and the one still being written, in the application's
/// storage. Hidden, so they are not among its names.
const PICKED: &str = ".picked";
const PICKING: &str = ".picking";
const SAVING: &str = ".saving";

/// The request the user has not finished, and whether it opens a file.
static ASKED: Mutex<Option<(u64, bool)>> = Mutex::new(None);

fn asked(request: Result<u64, Error>, opening: bool) -> bool {
    let number = request.inspect_err(|e| println!("[APP] cannot choose: {e}"));
    let Ok(number) = number else {
        return false;
    };
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some((number, opening));
    true
}

impl Device {
    fn scratch(&self, name: &str) -> PathBuf {
        self.storage().directory().join(name)
    }

    /// Asks the user to choose a file with one of these endings, such as `"txt"`, or any file
    /// if there are none. What became of it is given by [`Device::chosen`]. `false` if the
    /// system refused: only the application on screen may ask.
    pub fn pick(&mut self, endings: &[&str]) -> bool {
        let request = (|| {
            // A new file, so that a copy still being made into the last one does not reach it.
            let _ = fs::remove_file(self.scratch(PICKING));
            let file = File::create(self.scratch(PICKING))?;
            let endings = endings.iter().map(|&e| e.to_owned()).collect();
            Ok(connect(picker::NAME)?
                .invoke_with_files::<picker::Open>(&endings, &[file.as_fd()])?)
        })();
        asked(request, true)
    }

    /// Asks the user where to keep `contents` as a file, suggesting `name`. What became of it
    /// is given by [`Device::chosen`].
    pub fn save_to(&mut self, name: &str, contents: &[u8]) -> bool {
        let path = self.scratch(SAVING);
        let request = (|| {
            fs::write(&path, contents)?;
            let file = File::open(&path)?;
            Ok(connect(picker::NAME)?
                .invoke_with_files::<picker::Save>(&name.to_owned(), &[file.as_fd()])?)
        })();
        // The system holds it open.
        let _: io::Result<()> = fs::remove_file(&path);
        asked(request, false)
    }

    /// How the last [`Device::pick`] or [`Device::save_to`] went, given once, when the user
    /// has finished. Ask from [`crate::App::update`].
    pub fn chosen(&mut self) -> Option<Chosen> {
        let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
        let (number, opening) = (*asked)?;
        let found =
            connect(picker::NAME).and_then(|mut p| Ok(p.invoke::<picker::Outcome>(&number)?));
        let choice = found.unwrap_or(Choice::Failed);
        let chosen = match choice {
            Choice::Waiting => return None,
            Choice::Done(name) if opening => {
                let path = self.scratch(PICKED);
                match fs::rename(self.scratch(PICKING), &path) {
                    Ok(()) => Chosen::Opened { path, name },
                    Err(_) => Chosen::Failed,
                }
            }
            Choice::Done(name) => Chosen::Saved(name),
            Choice::Cancelled => Chosen::Cancelled,
            Choice::Failed => Chosen::Failed,
        };
        *asked = None;
        if opening && !matches!(chosen, Chosen::Opened { .. }) {
            let _ = fs::remove_file(self.scratch(PICKING));
        }
        Some(chosen)
    }
}
