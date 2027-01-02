//! What goes into a crash report besides how the program ended. Reports are made here and
//! nowhere else, and a report is something a user may send to a stranger: so nothing is taken
//! from what a program printed, and what it says of itself is cleared of anything that could be
//! a secret.

use rd_interfaces::log::Trace;

/// What separates the parts of a report's one line.
pub const PART: &str = " | ";
/// The most a report may take, in characters.
pub const REPORT: usize = 4096;
/// The most of a message, of a name and of a frame of the stack.
const TEXT: usize = 120;
const NAME: usize = 80;
const FRAME: usize = 160;
const CAUSES: usize = 4;
const FRAMES: usize = 16;
const PATH: usize = 80;
/// Processes remembered; the one longest silent is forgotten first.
const PROCESSES: usize = 64;
/// A word this long is more likely a key than a word.
const LONGEST: usize = 24;
const REMOVED: &str = "[removed]";

/// Words after which what follows is likely what they name.
const NAMING: [&str; 10] = [
    "password",
    "passwd",
    "passphrase",
    "token",
    "secret",
    "key",
    "bearer",
    "authorization",
    "cookie",
    "pin",
];

/// Whether a word could be a secret, an address or somebody's data.
fn telling(word: &str) -> bool {
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let letters = word.chars().any(char::is_alphabetic);
    let inner = |c| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .contains(c)
    };
    word.chars().count() > LONGEST
        // An address of a person, of a page or of a file.
        || inner('@')
        || word.contains("://")
        || word.contains(['/', '\\', '=', '?', '&', '%', '+'])
        // A number long enough to name someone, or letters and digits mixed as in a key.
        || digits >= 5
        || (letters && digits >= 2 && word.len() >= 8)
}

/// A message written in a program's source, fit to be shared.
fn clear(text: &str) -> String {
    let mut words = Vec::new();
    let mut hiding = false;
    for word in text.split(|c: char| c.is_whitespace() || c.is_control() || c == '|') {
        if word.is_empty() {
            continue;
        }
        if hiding {
            // Everything after a name for a secret goes with it.
            words.push(REMOVED);
            break;
        }
        let name = word.trim_end_matches([':', '=']).to_ascii_lowercase();
        let named = name.len() < word.len() || name == "bearer";
        hiding = named && NAMING.iter().any(|n| name.ends_with(n));
        if !hiding && telling(word) {
            words.push(REMOVED);
        } else {
            words.push(word);
        }
    }
    words.join(" ").chars().take(TEXT).collect()
}

/// A name from compiled code, of a type or a function with its place: only the characters such
/// a name has, so that it can be no address and break no line.
fn symbol(name: &str, most: usize) -> String {
    let code = |c: &char| c.is_ascii_alphanumeric() || " _:<>{}()[]&',;.*#$/-".contains(*c);
    name.chars().filter(code).take(most).collect()
}

/// A source file as the compiler names it, without the folders of the computer it was built on.
/// `None` if it is not one.
fn source(file: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./\\".contains(c);
    if !file.ends_with(".rs") || !file.chars().all(plain) {
        return None;
    }
    let mut last: Vec<&str> = file.rsplit(['/', '\\']).take(3).collect();
    last.reverse();
    let path = last.join("/");
    (path.len() <= PATH).then_some(path)
}

fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts
        .into_iter()
        .map(|part| format!("{PART}{part}"))
        .collect()
}

fn frames(stack: Vec<String>) -> impl Iterator<Item = String> {
    let stack = stack.into_iter().take(FRAMES);
    stack.map(|frame| format!("frame {}", symbol(&frame, FRAME)))
}

#[derive(Default)]
struct Process {
    version: Option<u32>,
    panic: Vec<String>,
}

/// What running programs have said, by user and process.
#[derive(Default)]
pub struct Traces {
    /// The one longest silent first.
    processes: Vec<((u32, u32), Process)>,
}

impl Traces {
    /// Takes what a process says of itself. An error it has caught is a report by itself:
    /// its type, and the parts of the report.
    pub fn add(&mut self, uid: u32, pid: u32, trace: Trace) -> Option<(String, String)> {
        let of = (uid, pid);
        let mut process = match self.processes.iter().position(|(who, _)| *who == of) {
            Some(at) => self.processes.remove(at).1,
            None => Process::default(),
        };
        let mut caught = None;
        match trace {
            Trace::Version(version) => process.version = Some(version),
            Trace::Caught {
                kind,
                which,
                causes,
                stack,
            } => {
                let causes = causes.into_iter().take(CAUSES);
                let version = process.version.map(|v| format!("version {v}"));
                let parts = version
                    .into_iter()
                    .chain([format!("which {}", symbol(&which, NAME))])
                    .chain(causes.map(|c| format!("cause {}", symbol(&c, NAME))))
                    .chain(frames(stack));
                caught = Some((symbol(&kind, NAME), joined(parts)));
            }
            Trace::Panic {
                file,
                line,
                column,
                message,
                stack,
            } => {
                let at = source(&file).map(|file| format!("at {file}:{line}:{column}"));
                let said = message.map(|message| format!("said {}", clear(&message)));
                process.panic = at.into_iter().chain(said).chain(frames(stack)).collect();
            }
        }
        self.processes.push((of, process));
        if self.processes.len() > PROCESSES {
            self.processes.remove(0);
        }
        caught
    }

    /// The parts of the report on a process that has ended, which is then forgotten.
    pub fn take(&mut self, uid: u32, pid: u32) -> String {
        let of = (uid, pid);
        let Some(at) = self.processes.iter().position(|(who, _)| *who == of) else {
            return String::new();
        };
        let process = self.processes.remove(at).1;
        let version = process.version.map(|v| format!("version {v}"));
        joined(version.into_iter().chain(process.panic))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_could_be_a_secret_is_removed() {
        for secret in [
            "sk-live-9f8e7d6c5b4a",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln",
            "someone@example.com",
            "https://example.com/reset?t=abc",
            "9876543210",
            "/data/home/notes.txt",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        ] {
            let said = clear(&format!("failed for {secret} today"));
            assert_eq!(said, "failed for [removed] today", "{secret}");
        }
        assert_eq!(clear("password: hunter two"), "password: [removed]");
        assert_eq!(clear("Bearer abc"), "Bearer [removed]");
        assert_eq!(clear("the token was refused"), "the token was refused");
        assert_eq!(clear("index 12 of 3\n| x"), "index 12 of 3 x");
    }

    #[test]
    fn a_report_has_what_its_own_process_said() {
        let mut traces = Traces::default();
        traces.add(10_100, 7, Trace::Version(3));
        let caught = traces.add(
            10_100,
            7,
            Trace::Caught {
                kind: "app::Error".into(),
                which: "Refused".into(),
                causes: vec!["std::io::Error | TimedOut".into()],
                stack: vec!["app::load (app/src/main.rs:4)".into()],
            },
        );
        let (kind, parts) = caught.unwrap();
        assert_eq!(kind, "app::Error");
        assert_eq!(
            parts,
            " | version 3 | which Refused | cause std::io::Error  TimedOut | frame app::load (app/src/main.rs:4)"
        );
        let panic = Trace::Panic {
            file: "/home/someone/code/app/src/main.rs".into(),
            line: 4,
            column: 5,
            message: None,
            stack: vec!["app::load".into(); FRAMES + 3],
        };
        traces.add(10_100, 7, panic);
        let report = traces.take(10_100, 7);
        assert!(report.starts_with(" | version 3 | at app/src/main.rs:4:5 | frame app::load"));
        assert!(!report.contains("someone"));
        assert_eq!(report.matches("frame ").count(), FRAMES);
        assert!(traces.take(10_100, 7).is_empty());
    }
}
