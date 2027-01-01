//! What comes up over a screen: menus, questions and the progress of a job.

use super::Msg;
use crate::{Dialog, Files, Naming, Sure, items};
use rd_sdk::design::{self, Tone, dialog as ask, menu, popup};

/// A long job, how far it has got and the way to stop it.
fn job(files: &Files) -> design::Dialog<Msg> {
    let (done, total) = files.progress;
    let part = (done * 1000).checked_div(total).unwrap_or(0).min(1000) as u32;
    menu("Working", ("Cancel", Msg::StopJob))
        .text(format!("{}%", part / 10))
        .progress(part)
        .dismiss(Msg::Ignore)
}

/// The menu, the details, the question or the job that is up.
pub(super) fn dialog(files: &Files) -> Option<design::Dialog<Msg>> {
    if files.job.is_some() {
        return Some(job(files));
    }
    Some(match files.dialog.as_ref()? {
        Dialog::Menu(options) => {
            // From the three dots it drops down beside them; for what is chosen, whose button
            // is at the bottom, it comes up from there.
            let mut shown = if files.selecting {
                menu(files.title(), ("Cancel", Msg::Dismiss))
            } else {
                popup(Msg::Dismiss)
            };
            for (at, &name) in options.iter().enumerate() {
                let tone = if name.starts_with("Empty") {
                    Tone::Danger
                } else {
                    Tone::Quiet
                };
                shown = shown.choice(name, Msg::Choose(at), tone);
            }
            shown
        }
        Dialog::Details(rows) => {
            let lines: Vec<String> = rows
                .iter()
                .map(|(what, value)| format!("{what}: {value}"))
                .collect();
            menu("Details", ("Close", Msg::Dismiss)).text(lines.join("\n"))
        }
        Dialog::Name(naming, name) => {
            let (title, yes) = match naming {
                Naming::Folder => ("New folder", "Create"),
                Naming::File => ("New text file", "Create"),
                Naming::Rename(_) => ("Rename", "Rename"),
                Naming::Archive(_) => ("Compress to zip", "Compress"),
            };
            let cancel = ("Cancel", Msg::Dismiss);
            ask(title, "", cancel, (yes, Msg::Yes, Tone::Usual))
                .field(name, "Name", Msg::Name)
                .submit(Msg::Yes)
        }
        Dialog::Confirm(sure) => {
            let (title, yes) = match sure {
                Sure::Delete(paths) => {
                    let title = format!("Delete {} for good?", items(paths.len()));
                    (title, "Delete")
                }
                Sure::EmptyBin => ("Empty the recycle bin?".to_owned(), "Empty"),
            };
            let cancel = ("Cancel", Msg::Dismiss);
            ask(
                title,
                "This cannot be undone.",
                cancel,
                (yes, Msg::Yes, Tone::Danger),
            )
        }
        // Back must not throw the changes away.
        Dialog::Unsaved => {
            let save = ("Save", Msg::Yes, Tone::Usual);
            ask("Save changes?", "", ("Discard", Msg::No), save).dismiss(Msg::Dismiss)
        }
    })
}
