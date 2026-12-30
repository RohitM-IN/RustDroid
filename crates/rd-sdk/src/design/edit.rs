//! Editing text at a cursor. Positions are byte offsets that lie between characters.

use crate::{Typed, wrap};
use std::ops::Range;

/// `at`, moved back to where a character begins if it is within one or past the end.
pub(super) fn boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The text and the cursor after a key, or `None` if the key changes nothing. Where only one
/// line can be, `lines` is false.
pub(super) fn apply(text: &str, at: usize, typed: Typed, lines: bool) -> Option<(String, usize)> {
    let mut at = boundary(text, at);
    let mut new = text.to_owned();
    match typed {
        Typed::Char(c) => {
            new.insert(at, c);
            at += c.len_utf8();
        }
        Typed::Enter if lines => {
            new.insert(at, '\n');
            at += 1;
        }
        Typed::Delete => {
            at -= new[..at].chars().next_back()?.len_utf8();
            new.remove(at);
        }
        _ => return None,
    }
    Some((new, at))
}

/// Where each line of `text` wrapped to `width` is within it.
fn ranges(text: &str, width: u32, measure: impl Fn(&str) -> u32) -> Vec<Range<usize>> {
    let mut all = Vec::new();
    let mut start = 0;
    for written in text.split('\n') {
        let mut at = start;
        for line in wrap(written, width, &measure) {
            all.push(at..at + line.len());
            at += line.len();
        }
        start += written.len() + 1;
    }
    all
}

/// The lines of an editor, and which of them show: `room` of them, ending with the cursor's.
pub(super) struct Lines {
    pub(super) all: Vec<Range<usize>>,
    pub(super) first: usize,
    /// The line the cursor is in.
    pub(super) at: usize,
}

impl Lines {
    pub(super) fn new(
        text: &str,
        width: u32,
        room: usize,
        caret: usize,
        measure: impl Fn(&str) -> u32,
    ) -> Self {
        let all = ranges(text, width, measure);
        let at = all.iter().rposition(|l| l.start <= caret).unwrap_or(0);
        let first = (at + 1).saturating_sub(room.max(1));
        Self { all, first, at }
    }

    /// The furthest a cursor can be put in a line and still be in it.
    pub(super) fn end_of(&self, text: &str, line: usize) -> usize {
        let end = self.all[line].end;
        let wrapped = self.all.get(line + 1).is_some_and(|next| next.start == end);
        if wrapped {
            boundary(text, end - 1)
        } else {
            end
        }
    }
}

/// The boundary in `line` nearest to `x` from where it starts.
pub(super) fn nearest(line: &str, x: u32, measure: impl Fn(&str) -> u32) -> usize {
    line.char_indices()
        .map(|(at, _)| at)
        .chain([line.len()])
        .min_by_key(|&at| measure(&line[..at]).abs_diff(x))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(text: &str) -> u32 {
        text.chars().count() as u32
    }

    #[test]
    fn keys_edit_at_the_cursor() {
        let typed = |at, typed| apply("aé", at, typed, false);
        assert_eq!(typed(1, Typed::Char('b')), Some(("abé".into(), 2)));
        assert_eq!(typed(3, Typed::Delete), Some(("a".into(), 1)));
        assert_eq!(typed(0, Typed::Delete), None);
        assert_eq!(typed(1, Typed::Enter), None);
    }

    #[test]
    fn a_tap_finds_its_line_and_place() {
        let lines = Lines::new("one two\n\nsix", 4, 2, 12, count);
        assert_eq!(lines.all, [0..4, 4..7, 8..8, 9..12]);
        assert_eq!((lines.first, lines.at), (2, 3));
        assert_eq!(lines.end_of("one two\n\nsix", 0), 3);
        assert_eq!(nearest("six", 2, count), 2);
        assert_eq!(nearest("six", 9, count), 3);
    }
}
