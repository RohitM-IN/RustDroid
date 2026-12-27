//! The log service's: what may reach the console, and what is kept to be read later.

use crate::MAX_VALUE;
use rd_interfaces::log::{Kind, Level, Record};
use std::collections::VecDeque;

/// Roughly the most a page takes, well inside one frame.
const PAGE_BYTES: usize = 48 * 1024;
/// Roughly what a record takes besides its message.
const RECORD_BYTES: usize = 32;

/// Makes a message safe to print on one console line.
pub fn sanitize(message: &str) -> String {
    message
        .chars()
        .take(MAX_VALUE)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// One history, holding as many of the newest records as fit its budget of bytes.
struct History {
    records: VecDeque<Record>,
    bytes: usize,
    budget: usize,
}

impl History {
    fn push(&mut self, record: Record) {
        self.bytes += RECORD_BYTES + record.message.len();
        self.records.push_back(record);
        while self.bytes > self.budget {
            let Some(oldest) = self.records.pop_front() else {
                break;
            };
            self.bytes -= RECORD_BYTES + oldest.message.len();
        }
    }
}

/// The recent logs and crashes, numbered in one sequence. Each is also a line of text, which is
/// how it is stored.
pub struct Journal {
    last: u64,
    logs: History,
    crashes: History,
}

impl Journal {
    pub fn new(log_bytes: usize, crash_bytes: usize) -> Self {
        let history = |budget| History {
            records: VecDeque::new(),
            bytes: 0,
            budget,
        };
        Self {
            last: 0,
            logs: history(log_bytes),
            crashes: history(crash_bytes),
        }
    }

    fn history(&mut self, kind: Kind) -> &mut History {
        match kind {
            Kind::Log => &mut self.logs,
            Kind::Crash => &mut self.crashes,
        }
    }

    /// Takes back stored lines, oldest first. A line cut short by power loss is skipped.
    pub fn restore(&mut self, kind: Kind, lines: &str) {
        for record in lines.split_inclusive('\n').filter_map(parse) {
            self.last = self.last.max(record.sequence);
            self.history(kind).push(record);
        }
    }

    /// Keeps a record, and returns the line to store. The message must be [`sanitize`]d.
    pub fn add(
        &mut self,
        kind: Kind,
        level: Level,
        (pid, uid): (u32, u32),
        time_ms: u64,
        message: String,
    ) -> String {
        self.last += 1;
        let line = format!("{} {time_ms} {level:?} {pid} {uid} {message}\n", self.last);
        let sequence = self.last;
        self.history(kind).push(Record {
            sequence,
            time_ms,
            level,
            pid,
            uid,
            message,
        });
        line
    }

    /// The newest records older than `before`, newest first, as many as fit one reply.
    pub fn page(&mut self, kind: Kind, before: Option<u64>) -> Vec<Record> {
        let mut bytes = 0;
        self.history(kind)
            .records
            .iter()
            .rev()
            .filter(|r| before.is_none_or(|before| r.sequence < before))
            .take_while(|r| {
                bytes += RECORD_BYTES + r.message.len();
                bytes <= PAGE_BYTES
            })
            .cloned()
            .collect()
    }
}

fn parse(line: &str) -> Option<Record> {
    let mut fields = line.strip_suffix('\n')?.splitn(6, ' ');
    let sequence = fields.next()?.parse().ok()?;
    let time_ms = fields.next()?.parse().ok()?;
    let level = match fields.next()? {
        "Info" => Level::Info,
        "Warn" => Level::Warn,
        "Error" => Level::Error,
        _ => return None,
    };
    Some(Record {
        sequence,
        time_ms,
        level,
        pid: fields.next()?.parse().ok()?,
        uid: fields.next()?.parse().ok()?,
        message: fields.next()?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(journal: &mut Journal, kind: Kind, message: &str) -> String {
        journal.add(kind, Level::Warn, (7, 901), 5, message.into())
    }

    #[test]
    fn log_messages_cannot_forge_lines() {
        assert_eq!(sanitize("a\n[READY]\x1b"), "a [READY] ");
    }

    #[test]
    fn records_survive_as_lines_and_numbering_goes_on() {
        let mut journal = Journal::new(1024, 1024);
        let first = add(&mut journal, Kind::Log, "two  words ");
        let second = add(&mut journal, Kind::Log, "");
        let mut restored = Journal::new(1024, 1024);
        restored.restore(Kind::Log, &format!("{first}junk\n{second}9 5 Info 1"));
        assert_eq!(
            restored.page(Kind::Log, None),
            journal.page(Kind::Log, None)
        );
        assert!(add(&mut restored, Kind::Crash, "x").starts_with("3 5 Warn 7 901 x"));
    }

    #[test]
    fn chatter_is_bounded_and_leaves_crashes_alone() {
        let mut journal = Journal::new(400, 400);
        add(&mut journal, Kind::Crash, "crashed");
        for _ in 0..100 {
            add(&mut journal, Kind::Log, "chatter");
        }
        assert_eq!(
            journal.page(Kind::Log, None).len(),
            400 / (RECORD_BYTES + 7)
        );
        assert_eq!(journal.page(Kind::Crash, None)[0].message, "crashed");
    }

    #[test]
    fn pages_fit_a_reply_and_follow_on() {
        let mut journal = Journal::new(1024 * 1024, 0);
        let long = "é".repeat(MAX_VALUE);
        for _ in 0..50 {
            add(&mut journal, Kind::Log, &long);
        }
        let first = journal.page(Kind::Log, None);
        assert_eq!(first[0].sequence, 50);
        assert!(first.len() * long.len() <= PAGE_BYTES);
        let oldest = first[first.len() - 1].sequence;
        assert_eq!(
            journal.page(Kind::Log, Some(oldest))[0].sequence,
            oldest - 1
        );
        assert!(journal.page(Kind::Log, Some(1)).is_empty());
    }
}
