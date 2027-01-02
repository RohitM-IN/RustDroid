//! Passing a file or text from the application on screen to another, which it opens.

use super::library::{file_targets, shares, text_targets};
use super::system::open;
use crate::apps::{Apps, Handover};
use rd_interfaces::apps::{
    CopyFile, FileTargets, OpenFile, Opening, STATE, SendText, TakeFile, TakeText, TextTargets,
};
use rd_ipc_core::{CallError, Method, Request, dispatch};
use rd_service::Error;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::OwnedFd;

/// The largest file a copy is made of.
const MOST: u64 = 512 << 20;

/// A file in a place that applications share, named without any way out of it.
fn shared_path(path: &str) -> bool {
    (path.starts_with("/shared/") || path.starts_with("/sdcard/"))
        && !path.split('/').any(|part| part == "..")
}

fn failed(error: Error) -> CallError {
    CallError::Failed(error.to_string())
}

/// The name at the end of a path, if it is one a file can be made with.
fn name_of(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let plain = !matches!(name, "" | "." | "..") && name.len() <= 255;
    (plain && !name.chars().any(char::is_control)).then_some(name)
}

/// A regular file sent with a call: a pipe or a device could be read or written for ever.
fn regular(mut files: Vec<OwnedFd>) -> Result<File, CallError> {
    let file = files.pop().map(File::from);
    file.filter(|f| f.metadata().is_ok_and(|m| m.is_file()))
        .ok_or(CallError::InvalidArguments)
}

/// A file on its way to an application.
pub(super) struct Passed {
    opening: Opening,
    file: File,
}

/// What is waiting for an application to ask for it.
#[derive(Default)]
pub(super) struct Waiting {
    file: Handover<Passed>,
    /// Taken, but still to be copied.
    copy: Handover<Passed>,
    text: Handover,
}

/// Whether this is a call about passing something on. The application on screen may make any
/// of them; who it may pass to is looked at in each.
pub(super) fn handles(method: u16) -> bool {
    [
        OpenFile::ID,
        TakeFile::ID,
        TextTargets::ID,
        SendText::ID,
        TakeText::ID,
        FileTargets::ID,
        CopyFile::ID,
    ]
    .contains(&method)
}

pub(super) fn call(
    apps: &mut Apps,
    waiting: &mut Waiting,
    request: &Request,
    files: Vec<OwnedFd>,
) -> Result<Vec<u8>, CallError> {
    match request.method {
        OpenFile::ID => dispatch::<OpenFile>(request, |(id, path)| {
            let from = apps.foreground().map(str::to_owned);
            let name = name_of(&path).ok_or(CallError::InvalidArguments)?;
            let takers = file_targets(from.as_deref(), name);
            if !takers.iter().any(|a| a.id == id) {
                return Err(CallError::PermissionDenied);
            }
            let file = regular(files)?;
            // The path itself only between two that may read it.
            let direct = shared_path(&path) && shares(from.as_deref()) && shares(Some(&id));
            let opening = Opening {
                name: name.to_owned(),
                path: direct.then(|| path.clone()),
            };
            open(apps, &id).map_err(failed)?;
            println!("[APPS] opened {id}");
            waiting.file.put(id, Passed { opening, file });
            Ok(())
        }),
        TakeFile::ID => dispatch::<TakeFile>(request, |()| {
            let front = apps.foreground();
            let Some(passed) = waiting.file.take(front) else {
                return Ok(None);
            };
            let opening = passed.opening.clone();
            if let (None, Some(id)) = (&opening.path, front) {
                waiting.copy.put(id.to_owned(), passed);
            }
            Ok(Some(opening))
        }),
        TextTargets::ID => {
            dispatch::<TextTargets>(request, |()| Ok(text_targets(apps.foreground())))
        }
        FileTargets::ID => {
            dispatch::<FileTargets>(request, |name| Ok(file_targets(apps.foreground(), &name)))
        }
        SendText::ID => dispatch::<SendText>(request, |(id, text)| {
            let takers = text_targets(apps.foreground());
            if text.len() > STATE || !takers.iter().any(|a| a.id == id) {
                return Err(CallError::PermissionDenied);
            }
            open(apps, &id).map_err(failed)?;
            println!("[APPS] opened {id}");
            waiting.text.put(id, text);
            Ok(())
        }),
        _ => dispatch::<TakeText>(request, |()| Ok(waiting.text.take(apps.foreground()))),
    }
}

/// What is left to copy for the application on screen.
pub(super) fn to_copy(waiting: &mut Waiting, front: Option<&str>) -> Option<Passed> {
    waiting.copy.take(front)
}

/// Copies it into the file sent with the call. It may take a while, so nothing is locked.
pub(super) fn copy(
    request: &Request,
    passed: Option<Passed>,
    files: Vec<OwnedFd>,
) -> Result<Vec<u8>, CallError> {
    dispatch::<CopyFile>(request, |()| {
        let passed = passed.ok_or(CallError::PermissionDenied)?;
        let mut into = regular(files)?;
        let mut from = passed.file.take(MOST + 1);
        match io::copy(&mut from, &mut into) {
            Ok(copied) if copied <= MOST => Ok(()),
            Ok(_) => Err(CallError::Failed("the file is too large".into())),
            Err(error) => Err(CallError::Failed(error.to_string())),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn only_a_plain_name_is_passed_on() {
        assert_eq!(name_of("/shared/a.txt"), Some("a.txt"));
        assert_eq!(name_of("a"), Some("a"));
        for path in ["/shared/", "/shared/..", ".", "a/b\n"] {
            assert_eq!(name_of(path), None, "{path}");
        }
    }
}
