//! What a touch or a key asks of the gallery.

use crate::state::{Ask, Screen, Tab};
use rd_sdk::Typed;
use rd_sdk::design::{Date, Gesture};

#[derive(Clone)]
pub(crate) enum Msg {
    Show(Tab),
    Switch,
    Check,
    Press,
    Ask,
    Cancel,
    Reset,
    Dialog(Ask),
    /// Opens a whole page.
    Go(Screen),
    Leave,
    Place(usize),
    Email(String),
    Message(String),
    Send,
    Key(Typed),
    Gesture(Gesture),
    Dragged(i32),
    Select(usize),
    Sheet(bool),
    Refresh,
    Refreshed,
    Detail(bool),
    Volume(u32),
    Size(u32),
    Way(usize),
    Alarm(u32),
    Day(Date),
    Month(Date),
    Move(usize, usize),
    Name(String),
    Text(String),
    Number(String),
    Query(String),
    Open,
    Pick(usize),
    Secret(String),
    Chip(usize),
    Away(u32),
    Undo,
}
