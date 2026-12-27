//! A text of any size. The file stays on disk and is read where it is looked at; what is typed
//! is kept apart, and the two are put together when it is saved.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;

/// The most looked through for where a line begins or ends. A longer line is shown in pieces.
const REACH: u64 = 4096;

/// A run of the text: from the file, or from what was typed.
#[derive(Clone, Copy)]
struct Piece {
    typed: bool,
    start: u64,
    len: u64,
}

pub struct Doc {
    file: File,
    typed: Vec<u8>,
    pieces: Vec<Piece>,
    len: u64,
}

/// A line as it is shown.
#[derive(Debug, Clone)]
pub struct Line {
    pub start: u64,
    pub end: u64,
    pub text: String,
    /// Each character: where it is in the text, and where it ends across the screen.
    pub ends: Vec<(u64, u32)>,
}

impl Doc {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let whole = Piece {
            typed: false,
            start: 0,
            len,
        };
        Ok(Self {
            file,
            typed: Vec::new(),
            pieces: if len > 0 { vec![whole] } else { Vec::new() },
            len,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    /// The bytes from `from` up to `to`, or fewer at the end.
    pub fn read(&self, from: u64, to: u64) -> Vec<u8> {
        let to = to.min(self.len);
        let mut found = Vec::with_capacity(to.saturating_sub(from) as usize);
        let mut at = 0;
        for piece in &self.pieces {
            let (first, last) = (from.max(at), to.min(at + piece.len));
            if first < last {
                let start = piece.start + (first - at);
                let count = (last - first) as usize;
                if piece.typed {
                    let start = start as usize;
                    found.extend_from_slice(&self.typed[start..start + count]);
                } else {
                    let old = found.len();
                    found.resize(old + count, 0);
                    // Short only if the file was cut under us; the rest reads as spaces.
                    if self.file.read_exact_at(&mut found[old..], start).is_err() {
                        found[old..].fill(b' ');
                    }
                }
            }
            at += piece.len;
            if at >= to {
                break;
            }
        }
        found
    }

    /// The number of the piece that begins at `at`, splitting one if need be.
    fn split(&mut self, at: u64) -> usize {
        let mut start = 0;
        for number in 0..self.pieces.len() {
            let piece = self.pieces[number];
            if at == start {
                return number;
            }
            if at < start + piece.len {
                let first = at - start;
                self.pieces[number].len = first;
                let rest = Piece {
                    typed: piece.typed,
                    start: piece.start + first,
                    len: piece.len - first,
                };
                self.pieces.insert(number + 1, rest);
                return number + 1;
            }
            start += piece.len;
        }
        self.pieces.len()
    }

    pub fn insert(&mut self, at: u64, bytes: &[u8]) {
        let next = self.split(at.min(self.len));
        let added = Piece {
            typed: true,
            start: self.typed.len() as u64,
            len: bytes.len() as u64,
        };
        self.typed.extend_from_slice(bytes);
        self.len += added.len;
        // Typing on from the last character only makes its piece longer.
        match next.checked_sub(1).map(|n| &mut self.pieces[n]) {
            Some(before) if before.typed && before.start + before.len == added.start => {
                before.len += added.len;
            }
            _ => self.pieces.insert(next, added),
        }
    }

    pub fn remove(&mut self, from: u64, to: u64) {
        let first = self.split(from);
        let last = self.split(to.min(self.len));
        self.pieces.drain(first..last);
        self.len -= to.min(self.len) - from;
    }

    /// Where the character before `at` begins.
    pub fn before(&self, at: u64) -> u64 {
        let from = at.saturating_sub(4);
        let bytes = self.read(from, at);
        let start = bytes.iter().rposition(|&b| b & 0xC0 != 0x80);
        from + start.unwrap_or(0) as u64
    }

    /// Where the run beginning at `start` ends: at its line break, at the end of the text, or
    /// part way through a line too long to take at once.
    fn run_end(&self, start: u64) -> u64 {
        let bytes = self.read(start, start + REACH);
        if let Some(found) = bytes.iter().position(|&b| b == b'\n') {
            return start + found as u64;
        }
        if start + REACH >= self.len {
            return self.len;
        }
        let mut cut = (start / REACH + 1) * REACH;
        // Not through the middle of a character.
        for _ in 0..3 {
            let inside = self
                .read(cut, cut + 1)
                .first()
                .is_some_and(|&b| b & 0xC0 == 0x80);
            if inside && cut > start + 1 {
                cut -= 1;
            }
        }
        cut
    }

    /// Where the run after the one ending at `end` begins.
    fn after(&self, end: u64) -> Option<u64> {
        if self.read(end, end + 1) == b"\n" {
            Some(end + 1)
        } else {
            (end < self.len).then_some(end)
        }
    }

    /// Where the run holding `at` begins.
    fn run_start(&self, at: u64) -> u64 {
        let from = at.saturating_sub(REACH);
        let bytes = self.read(from, at);
        let mut start = match bytes.iter().rposition(|&b| b == b'\n') {
            Some(found) => from + found as u64 + 1,
            None => from / REACH * REACH,
        };
        while self
            .read(start, start + 1)
            .first()
            .is_some_and(|&b| b & 0xC0 == 0x80)
        {
            start -= 1;
        }
        loop {
            let end = self.run_end(start);
            match self.after(end) {
                Some(next) if next <= at => start = next,
                _ => return start,
            }
        }
    }

    /// The run from `start`, broken into lines no wider than `width`, each beginning at `left`.
    fn wrap(&self, start: u64, left: u32, width: u32, measure: &dyn Fn(char) -> u32) -> Vec<Line> {
        let end = self.run_end(start);
        let bytes = self.read(start, end);
        let empty = |at| Line {
            start: at,
            end: at,
            text: String::new(),
            ends: Vec::new(),
        };
        let mut lines = Vec::new();
        let mut line = empty(start);
        let (mut x, mut at) = (left, start);
        for part in bytes.utf8_chunks() {
            let odd = (!part.invalid().is_empty()).then_some(('\u{fffd}', part.invalid().len()));
            let chars = part.valid().chars().map(|c| (c, c.len_utf8()));
            for (c, taken) in chars.chain(odd) {
                let wide = if c == '\r' { 0 } else { measure(c) };
                if x + wide > width && !line.ends.is_empty() {
                    // A word that does not fit goes whole to the next line, unless it is all
                    // there is.
                    let space = line.text.chars().rev().position(|c| c == ' ');
                    let kept = space
                        .filter(|_| c != ' ')
                        .map_or(line.ends.len(), |back| line.ends.len() - back);
                    let moved = line.ends.split_off(kept);
                    let from = moved.first().map_or(at, |&(at, _)| at);
                    let shift = line.ends.last().map_or(0, |&(_, end)| end - left);
                    let text: String = line.text.chars().skip(kept).collect();
                    line.text = line.text.chars().take(kept).collect();
                    line.end = from;
                    let mut next = empty(from);
                    next.text = text;
                    next.ends = moved.iter().map(|&(at, x)| (at, x - shift)).collect();
                    x = next.ends.last().map_or(left, |&(_, end)| end);
                    lines.push(std::mem::replace(&mut line, next));
                }
                x += wide;
                if c != '\r' {
                    line.text.push(c);
                    line.ends.push((at, x));
                }
                at += taken as u64;
                line.end = at;
            }
        }
        lines.push(line);
        lines
    }

    /// The first `count` lines shown from the one holding `at`.
    pub fn lines(
        &self,
        at: u64,
        count: usize,
        left: u32,
        width: u32,
        measure: &dyn Fn(char) -> u32,
    ) -> Vec<Line> {
        let at = at.min(self.len);
        let mut start = self.run_start(at);
        let mut found = self.wrap(start, left, width, measure);
        let skip = found.iter().rposition(|l| l.start <= at).unwrap_or(0);
        found.drain(..skip);
        while found.len() < count {
            let Some(next) = self.after(self.run_end(start)) else {
                break;
            };
            start = next;
            found.extend(self.wrap(start, left, width, measure));
        }
        found.truncate(count);
        found
    }

    /// Where the line before the one beginning at `at` begins.
    pub fn line_before(
        &self,
        at: u64,
        left: u32,
        width: u32,
        measure: &dyn Fn(char) -> u32,
    ) -> Option<u64> {
        let start = self.run_start(at);
        let lines = self.wrap(start, left, width, measure);
        if let Some(line) = lines.iter().rev().find(|l| l.start < at) {
            return Some(line.start);
        }
        let previous = self.run_start(start.checked_sub(1)?);
        let lines = self.wrap(previous, left, width, measure);
        lines.last().map(|line| line.start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn ten(_: char) -> u32 {
        10
    }

    fn doc(name: &str, text: &[u8]) -> Doc {
        let roots = crate::disk::tests::roots(name);
        let path = roots.shared.join("t.txt");
        std::fs::write(&path, text).unwrap();
        Doc::open(&path).unwrap()
    }

    fn shown(doc: &Doc, at: u64) -> Vec<String> {
        let lines = doc.lines(at, 9, 0, 100, &ten);
        lines.into_iter().map(|line| line.text).collect()
    }

    #[test]
    fn edits_read_back_and_lines_wrap_both_ways() {
        let mut doc = doc("doc", b"one two three\nfour\n");
        assert_eq!(shown(&doc, 0), ["one two ", "three", "four", ""]);
        doc.insert(3, b"!");
        doc.insert(4, b"!");
        doc.remove(0, 1);
        assert_eq!(doc.read(0, doc.len()), b"ne!! two three\nfour\n");
        assert_eq!(doc.pieces.len(), 3);
        assert_eq!(doc.line_before(15, 0, 100, &ten), Some(9));
        assert_eq!(doc.line_before(9, 0, 100, &ten), Some(0));
        assert_eq!(doc.line_before(0, 0, 100, &ten), None);
    }

    #[test]
    fn a_line_too_long_is_shown_in_pieces_that_lose_nothing() {
        let text = "é".repeat(5000);
        let doc = doc("long", text.as_bytes());
        let lines = doc.lines(0, 2000, 0, 100, &ten);
        let joined: String = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(joined, text);
        let last = lines.last().unwrap().start;
        assert_eq!(
            doc.line_before(last, 0, 100, &ten),
            Some(lines[lines.len() - 2].start)
        );
    }

    #[test]
    fn a_large_text_is_no_slower_to_work_in() {
        let roots = crate::disk::tests::roots("large");
        let path = roots.shared.join("large.log");
        let line = "a line of an ordinary log, not too long\n";
        std::fs::write(&path, line.repeat(2_000_000)).unwrap();
        let started = Instant::now();
        let mut doc = Doc::open(&path).unwrap();
        let middle = doc.len() / 2;
        for _ in 0..200 {
            doc.insert(middle, b"x");
            assert_eq!(doc.lines(middle, 30, 0, 600, &ten).len(), 30);
            assert!(doc.line_before(doc.len() - 1, 0, 600, &ten).is_some());
        }
        let took = started.elapsed();
        println!("80 MB: {took:?} for 200 edits and redraws");
        assert!(took < Duration::from_secs(4), "{took:?}");
        std::fs::remove_file(path).unwrap();
    }
}
