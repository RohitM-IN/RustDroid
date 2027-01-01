//! How permissions are worded, the same wherever they are shown.

use crate::{Control, Row};
use rd_interfaces::permissions::{Choice, INTERNET, NETWORK_STATE, STORAGE_INFO, State};

/// The permission's name, as people read it.
pub fn permission_name(permission: &str) -> &'static str {
    match permission {
        NETWORK_STATE => "Network connections",
        STORAGE_INFO => "Storage space",
        INTERNET => "Internet",
        _ => "Unknown",
    }
}

/// Where a permission stands, as people read it.
pub fn permission_state(state: State) -> &'static str {
    match state {
        State::Granted => "Allowed",
        State::Once => "Allowed this time",
        State::Denied => "Not allowed",
        State::Undecided | State::Asking => "Ask every time",
    }
}

const CHOICES: [(&str, &str, Choice); 3] = [
    ("Allow", "allow", Choice::Allow),
    ("Ask every time", "ask", Choice::Ask),
    ("Don't allow", "deny", Choice::Deny),
];

/// A row that drops down the choices for a permission. Each command is `about`, a space and
/// the choice, which [`picked_permission`] reads back.
pub fn permission_row(row: Row, about: &str, state: State) -> Row {
    let current = match state {
        State::Granted => Choice::Allow,
        State::Denied => Choice::Deny,
        State::Once | State::Undecided | State::Asking => Choice::Ask,
    };
    let chosen = CHOICES.iter().position(|(_, _, c)| *c == current);
    let choices = CHOICES
        .iter()
        .map(|(title, word, _)| ((*title).to_owned(), format!("{about} {word}")));
    row.choose(chosen.unwrap_or(0), choices.collect())
}

/// A switch for a permission that is only ever on or off, such as the internet. Its command is
/// read back by [`picked_permission`] too.
pub fn permission_switch(row: Row, about: &str, state: State) -> Row {
    let on = state != State::Denied;
    let word = if on { "deny" } else { "allow" };
    row.control(Control::Switch(on))
        .does(format!("{about} {word}"))
}

/// What a command of a [`permission_row`] is about, and the choice it makes.
pub fn picked_permission(command: &str) -> Option<(&str, Choice)> {
    let (about, word) = command.rsplit_once(' ')?;
    let (_, _, choice) = CHOICES.iter().find(|(_, name, _)| *name == word)?;
    Some((about, *choice))
}
