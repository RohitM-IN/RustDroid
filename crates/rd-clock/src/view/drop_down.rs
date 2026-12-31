//! A list of choices that drops from the row it is for.

use crate::Message;
use rd_sdk::design::{Dialog, Tone, popup};

/// `names` under the row `title`, the `chosen` one marked. A tap elsewhere gives `close`.
pub(super) fn drop_down(
    title: &str,
    names: &[&str],
    chosen: usize,
    pick: impl Fn(usize) -> Message,
    close: Message,
) -> Dialog<Message> {
    let mut dialog = popup(close).under(title);
    for (at, &name) in names.iter().enumerate() {
        let tone = if at == chosen {
            Tone::Usual
        } else {
            Tone::Quiet
        };
        dialog = dialog.choice(name, pick(at), tone);
    }
    dialog
}
