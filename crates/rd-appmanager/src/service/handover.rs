//! Passing a file or text from the application on screen to another, which it opens.

use super::library::text_targets;
use super::system::open;
use crate::apps::{Apps, Handover};
use rd_interfaces::apps::{OpenFile, STATE, SendText, TakeFile, TakeText, TextTargets};
use rd_ipc_core::{CallError, Method, Request, dispatch};
use rd_service::Error;

/// The one application that may hand a file to another, and those that can take one.
const FILES: &str = "com.rustdroid.files";
const TAKES_FILES: [&str; 1] = ["com.rustdroid.notes"];

/// A file in a place that applications share, named without any way out of it.
fn shared_path(path: &str) -> bool {
    (path.starts_with("/shared/") || path.starts_with("/sdcard/"))
        && !path.split('/').any(|part| part == "..")
}

fn failed(error: Error) -> CallError {
    CallError::Failed(error.to_string())
}

/// What is waiting for an application to ask for it.
#[derive(Default)]
pub(super) struct Waiting {
    file: Handover,
    text: Handover,
}

/// Whether the application on screen, not being of the system, may make this call.
pub(super) fn allowed(method: u16, apps: &Apps) -> bool {
    [TakeFile::ID, TextTargets::ID, SendText::ID, TakeText::ID].contains(&method)
        || (method == OpenFile::ID && apps.foreground() == Some(FILES))
}

pub(super) fn handles(method: u16) -> bool {
    [
        OpenFile::ID,
        TakeFile::ID,
        TextTargets::ID,
        SendText::ID,
        TakeText::ID,
    ]
    .contains(&method)
}

pub(super) fn call(
    apps: &mut Apps,
    waiting: &mut Waiting,
    request: &Request,
) -> Result<Vec<u8>, CallError> {
    match request.method {
        OpenFile::ID => dispatch::<OpenFile>(request, |(id, path)| {
            if !TAKES_FILES.contains(&id.as_str()) || !shared_path(&path) {
                return Err(CallError::PermissionDenied);
            }
            open(apps, &id).map_err(failed)?;
            println!("[APPS] opened {id}");
            waiting.file.put(id, path);
            Ok(())
        }),
        TakeFile::ID => {
            dispatch::<TakeFile>(request, |()| Ok(waiting.file.take(apps.foreground())))
        }
        TextTargets::ID => dispatch::<TextTargets>(request, |()| {
            text_targets(apps.foreground()).map_err(failed)
        }),
        SendText::ID => dispatch::<SendText>(request, |(id, text)| {
            let takers = text_targets(apps.foreground()).map_err(failed)?;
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
