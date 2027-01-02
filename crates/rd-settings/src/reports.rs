//! Crash reports and the system log, as the log service keeps them. Reached from About phone.

use rd_interfaces::log::{Kind, Record};
use rd_settings_kit::{Error, Panel, Row, Section, group};
use rd_ui::time::{civil, offset};

/// The most records a page lists, newest first.
const MOST: usize = 100;

#[cfg(target_os = "linux")]
fn records(kind: Kind) -> Result<Vec<Record>, Error> {
    use rd_interfaces::log::{NAME, Read};
    Ok(rd_service::connect(NAME)?.invoke::<Read>(&(kind, None))?)
}

#[cfg(not(target_os = "linux"))]
fn records(_kind: Kind) -> Result<Vec<Record>, Error> {
    Ok(Vec::new())
}

/// When a record was made, in the time zone `minutes` ahead of UTC.
fn when(time_ms: u64, minutes: i32) -> String {
    let seconds = (time_ms / 1000).saturating_add_signed(i64::from(minutes) * 60);
    let (year, month, day) = civil(seconds);
    let of_day = seconds % 86_400;
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// What ended and why, from `NAME exited: WHY` or `NAME reported: TYPE`, and then the parts of
/// its trace.
fn parts(message: &str) -> (&str, &str, Vec<&str>) {
    let mut parts = message.split(" | ");
    let first = parts.next().unwrap_or_default();
    let (name, why) = first
        .split_once(" exited: ")
        .or_else(|| first.split_once(" reported: "))
        .unwrap_or((first, ""));
    (name, why, parts.collect())
}

/// The rows of a trace, each part of which starts with what it is.
fn trace(parts: &[&str]) -> Vec<Row> {
    let row = |part: &&str| {
        let (kind, rest) = part.split_once(' ').unwrap_or((part, ""));
        let title = match kind {
            "version" => "App version",
            "system" => "System version",
            "at" => "Panicked at",
            "said" => "Message",
            "which" => "Error",
            "cause" => "Caused by",
            "frame" => "in",
            _ => kind,
        };
        Row::new(title, rest)
    };
    parts.iter().map(row).collect()
}

/// The reason as init gives it, `Code(1)` or `Signal(11)`, in words.
fn reason(why: &str) -> String {
    let inside = |kind: &str| why.strip_prefix(kind)?.strip_suffix(')');
    if let Some(code) = inside("Code(") {
        format!("Stopped with code {code}")
    } else if let Some(signal) = inside("Signal(") {
        format!("Ended by signal {signal}")
    } else {
        why.to_owned()
    }
}

pub fn open(route: &str) -> Option<Box<dyn Panel>> {
    let (page, rest) = route.split_once('/').unwrap_or((route, ""));
    let kind = match page {
        "crashes" => Kind::Crash,
        "log" if rest.is_empty() => Kind::Log,
        _ => return None,
    };
    let one = match rest {
        "" => None,
        number => Some(number.parse().ok()?),
    };
    Some(Box::new(Reports {
        kind,
        one,
        records: Vec::new(),
        offset: 0,
    }))
}

struct Reports {
    kind: Kind,
    /// The number of the one crash shown, or none for the list.
    one: Option<u64>,
    records: Vec<Record>,
    offset: i32,
}

impl Reports {
    fn report(&self, record: &Record) -> Vec<Section> {
        let (name, why, said) = parts(&record.message);
        let mut sections = group(vec![
            Row::new("Application", name),
            Row::new("Why", reason(why)),
            Row::new("When", when(record.time_ms, self.offset)),
            Row::new("Process", record.pid.to_string()),
            Row::new("User", record.uid.to_string()),
        ]);
        if !said.is_empty() {
            sections.push(Section::new("Details", trace(&said)));
        }
        sections
    }

    fn row(&self, record: &Record) -> Row {
        let at = when(record.time_ms, self.offset);
        match self.kind {
            Kind::Crash => {
                let (name, why, _) = parts(&record.message);
                Row::new(name, format!("{at} · {}", reason(why)))
                    .opens(format!("about/crashes/{}", record.sequence))
            }
            Kind::Log => Row::new(
                format!("{at} · {:?}", record.level),
                record.message.as_str(),
            ),
        }
    }
}

impl Panel for Reports {
    fn title(&self) -> String {
        match (self.kind, self.one) {
            (Kind::Log, _) => "System log",
            (Kind::Crash, None) => "Crash reports",
            (Kind::Crash, Some(_)) => "Crash report",
        }
        .into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.records = records(self.kind)?;
        self.offset = offset();
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        if let Some(number) = self.one {
            let found = self.records.iter().find(|r| r.sequence == number);
            return match found {
                Some(record) => self.report(record),
                None => group(vec![Row::new("No longer kept", "")]),
            };
        }
        let rows: Vec<Row> = self
            .records
            .iter()
            .take(MOST)
            .map(|r| self.row(r))
            .collect();
        if rows.is_empty() {
            return group(vec![Row::new("Nothing to show", "")]);
        }
        group(rows)
    }

    fn searchable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_read() {
        assert_eq!(
            parts("a.b exited: Signal(11) | at x"),
            ("a.b", "Signal(11)", vec!["at x"])
        );
        assert_eq!(parts("a.b reported: a::Error"), ("a.b", "a::Error", vec![]));
        assert_eq!(when(86_400_000 + 3_723_000, 60), "1970-01-02 02:02:03");
        assert_eq!(reason("Code(1)"), "Stopped with code 1");
        assert_eq!(reason("Signal(11)"), "Ended by signal 11");
        assert!(open("crashes/12").is_some());
        assert!(open("crashes/x").is_none());
        assert!(open("log/1").is_none());
    }
}
