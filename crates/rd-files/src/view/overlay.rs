//! What comes up over a screen: menus, questions, progress and notices.

use super::*;
use crate::{Dialog, Files, Sure, items};
use rd_sdk::ui::{
    TextStyle, Tone, View, button, column, field, label as text, progress, row, space, strong,
};
use rd_sdk::{Rect, Screen, keyboard_top, sized, sizedf};

/// What can be chosen on what comes up over a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// By its place in the menu.
    Option(usize),
    Yes,
    No,
    /// Stops the job under way.
    Stop,
}

/// Puts a panel `under` pixels above the bottom of the screen.
fn above(panel: View<Chosen>, under: u32) -> View<Chosen> {
    column(vec![space(), panel, space().height(under)]).pad(36, 0)
}

/// `part`, `left` pixels in from the side of its panel.
fn inset(left: u32, part: View<Chosen>) -> View<Chosen> {
    row(vec![space().width(left), part])
}

fn heading_of(text: impl Into<String>) -> View<Chosen> {
    column(vec![space().height(34), strong(text, TextStyle::Heading)])
}

fn menu(options: &[&str]) -> View<Chosen> {
    let rows = options.iter().enumerate().map(|(at, &name)| {
        let tone = if name.starts_with("Empty") {
            Tone::Danger
        } else {
            Tone::Usual
        };
        column(vec![
            space().height(30),
            strong(name, TextStyle::Action).tone(tone),
        ])
        .pad(40, 0)
        .tap(Chosen::Option(at))
        .height(96)
    });
    let height = options.len() as u32 * 96 + 32;
    let panel = column(rows.collect()).pad(0, 16).raised().height(height);
    above(panel, 24)
}

fn details(rows: &[(&str, String)]) -> View<Chosen> {
    let height = rows.len() as u32 * 68 + 130;
    let mut parts = vec![heading_of("Details").height(110)];
    parts.extend(rows.iter().map(|(what, value)| {
        row(vec![
            text(*what, TextStyle::Detail).muted().width(160),
            text(value.as_str(), TextStyle::Detail),
        ])
        .height(68)
    }));
    above(column(parts).pad(36, 0).raised().height(height), 24)
}

/// The menu, the details or the question that is up.
pub fn dialog(dialog: &Dialog, typing: bool) -> View<Chosen> {
    let (title, warning, no, yes) = match dialog {
        Dialog::Menu(options) => return menu(options),
        Dialog::Details(rows) => return details(rows),
        Dialog::Name(naming, _) => {
            let (title, yes) = match naming {
                crate::Naming::Folder => ("New folder", "Create"),
                crate::Naming::File => ("New text file", "Create"),
                crate::Naming::Rename(_) => ("Rename", "Rename"),
                crate::Naming::Archive(_) => ("Compress to zip", "Compress"),
            };
            (title.to_owned(), "", "Cancel", yes)
        }
        Dialog::Confirm(Sure::Delete(paths)) => (
            format!("Delete {} for good?", items(paths.len())),
            "This cannot be undone.",
            "Cancel",
            "Delete",
        ),
        Dialog::Confirm(Sure::EmptyBin) => (
            "Empty the recycle bin?".to_owned(),
            "This cannot be undone.",
            "Cancel",
            "Empty",
        ),
        Dialog::Unsaved => ("Save changes?".to_owned(), "", "Discard", "Save"),
    };
    // The keyboard is beneath a question that asks for a name.
    let (middle, under) = match dialog {
        Dialog::Name(_, name) => (
            column(vec![
                field(name.as_str(), "Name", typing).height(80),
                space(),
            ]),
            rd_sdk::unsized_length(rd_sdk::area().height.saturating_sub(keyboard_top())) + 24,
        ),
        _ => (
            column(vec![
                space().height(16),
                inset(8, text(warning, TextStyle::Detail).muted()),
            ]),
            24,
        ),
    };
    let tone = if matches!(dialog, Dialog::Confirm(_)) {
        Tone::Danger
    } else {
        Tone::Usual
    };
    let answers = row(vec![
        button(no).tone(Tone::Quiet).tap(Chosen::No),
        button(yes).tone(tone).tap(Chosen::Yes),
    ])
    .gap(24);
    let panel = column(vec![
        inset(8, heading_of(title)).height(100),
        middle.height(96),
        answers.height(92),
        space(),
    ])
    .pad(28, 0)
    .raised()
    .height(316);
    above(panel, under)
}

/// How far a long job has got, and the way to stop it.
pub fn job(files: &Files) -> View<Chosen> {
    let (done, total) = files.progress;
    let part = (done * 1000).checked_div(total).unwrap_or(0).min(1000) as u32;
    let stop = button("Cancel").tone(Tone::Quiet).tap(Chosen::Stop);
    let panel = column(vec![
        heading_of("Working").height(96),
        text(format!("{}%", part / 10), TextStyle::Detail)
            .muted()
            .height(50),
        progress(part).height(16),
        space().height(28),
        row(vec![space(), stop.width(300), space()]).height(100),
    ])
    .pad(36, 0)
    .raised()
    .height(320);
    column(vec![space().height(540), panel, space()]).pad(36, 0)
}

/// What the last action came to, over whatever is showing.
pub(super) fn toast(files: &Files, screen: &mut Screen<'_>) {
    let theme = screen.theme;
    let fonts = screen.fonts;
    if files.note.is_empty() || files.dialog.is_some() {
        return;
    }
    let note = fit(&fonts.regular, &files.note, sized(560), sizedf(26.0));
    let width = fonts.regular.width(&note, sizedf(26.0)) + sized(64);
    let pill = Rect::new(
        (rd_sdk::area().width - width) / 2,
        bar_area().y - sized(80),
        width,
        sized(62),
    );
    screen.canvas.round(pill, sizedf(31.0), theme.text, 235);
    label(
        screen.canvas,
        &fonts.regular,
        &note,
        pill,
        sizedf(26.0),
        theme.top,
    );
}
