//! The journal together with its files, and the limits on what goes into them.

use crate::disk::Rotating;
use rd_interfaces::log::{Exit, Kind, Level, Record, Trace};
use rd_system_services::{Journal, Limiter, PART, REPORT, Traces, sanitize};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The size of one file. There are two of each history, the current and the one before.
const LOG_FILE: usize = 256 * 1024;
const CRASH_FILE: usize = 64 * 1024;

/// The one line of a report: how it begins, the system it happened on, and the rest. Longer
/// than a log message may be, and as safe to print.
fn report(first: String, said: &str) -> String {
    let line = format!(
        "{}{PART}system {}{said}",
        sanitize(&first),
        env!("CARGO_PKG_VERSION")
    );
    let plain = line.chars().map(|c| if c.is_control() { ' ' } else { c });
    plain.take(REPORT).collect()
}

pub struct Store {
    journal: Journal,
    /// Absent without a data partition: records then last until the restart.
    logs: Option<Rotating>,
    crashes: Option<Rotating>,
    writers: Limiter<u32>,
    crashers: Limiter<String>,
    /// What programs have said of themselves, in case they crash.
    traces: Traces,
    /// Whether a failure to store has been reported, so that it is said only once.
    failed: bool,
}

impl Store {
    pub fn open(directory: &Path) -> Self {
        let mut journal = Journal::new(2 * LOG_FILE, 2 * CRASH_FILE);
        let mut file = |kind, name, limit| {
            if !directory.is_dir() {
                return None;
            }
            match Rotating::open(directory, name, limit) {
                Ok((file, lines)) => {
                    journal.restore(kind, &lines);
                    Some(file)
                }
                Err(error) => {
                    println!("[LOG] cannot open {name}: {error}");
                    None
                }
            }
        };
        let logs = file(Kind::Log, "log", LOG_FILE);
        let crashes = file(Kind::Crash, "crash", CRASH_FILE);
        if !directory.is_dir() {
            println!("[LOG] no data partition; records will not survive a restart");
        }
        Self {
            journal,
            logs,
            crashes,
            writers: Limiter::new(100, Duration::from_millis(200)),
            crashers: Limiter::new(8, Duration::from_secs(600)),
            traces: Traces::default(),
            failed: false,
        }
    }

    /// Keeps a sanitized message, unless its user has been writing too much.
    pub fn write(&mut self, level: Level, caller: (u32, u32), message: String) {
        let Some(dropped) = self.writers.admit(caller.1, Instant::now()) else {
            return;
        };
        if dropped > 0 {
            let note = format!("{dropped} records from this user were not kept");
            self.keep(Kind::Log, Level::Warn, caller, note);
        }
        self.keep(Kind::Log, level, caller, message);
    }

    /// Takes what a program says of itself. An error it has caught is kept at once, beside
    /// the crashes and limited as they are.
    pub fn note(&mut self, (uid, pid): (u32, u32), name: Option<String>, trace: Trace) {
        let Some((kind, said)) = self.traces.add(uid, pid, trace) else {
            return;
        };
        let name = name.unwrap_or_else(|| format!("uid {uid}"));
        let Some(_) = self.crashers.admit(name.clone(), Instant::now()) else {
            return;
        };
        let message = report(format!("{name} reported: {kind}"), &said);
        self.keep(Kind::Crash, Level::Warn, (pid, uid), message);
    }

    /// Keeps a crash, unless the same program has been crashing over and over.
    pub fn crashed(&mut self, exit: Exit) {
        let said = self.traces.take(exit.uid, exit.pid);
        let Some(dropped) = self.crashers.admit(exit.name.clone(), Instant::now()) else {
            return;
        };
        let mut message = format!("{} exited: {}", exit.name, exit.reason);
        if dropped > 0 {
            message += &format!(" ({dropped} earlier crashes not kept)");
        }
        let message = report(message, &said);
        let caller = (exit.pid, exit.uid);
        self.keep(Kind::Crash, Level::Error, caller, message);
    }

    pub fn page(&mut self, kind: Kind, before: Option<u64>) -> Vec<Record> {
        self.journal.page(kind, before)
    }

    fn keep(&mut self, kind: Kind, level: Level, caller: (u32, u32), message: String) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let time = now.map_or(0, |since| since.as_millis() as u64);
        let line = self.journal.add(kind, level, caller, time, message);
        let (file, sync) = match kind {
            Kind::Log => (&mut self.logs, false),
            // Rare, and what is most wanted after a restart.
            Kind::Crash => (&mut self.crashes, true),
        };
        let Some(file) = file else { return };
        if let Err(error) = file.append(&line, sync)
            && !self.failed
        {
            self.failed = true;
            println!("[LOG] cannot store records: {error}");
        }
    }
}
