//! Date & time. Zones are fixed differences from UTC: there is no daylight saving.

use rd_settings_kit::{Control, Entry, Error, Icon, Outcome, Panel, Row, Section, group};
use rd_ui::time;

pub const ENTRY: Entry = Entry {
    title: "Date & time",
    icon: Icon::Time,
    route: "time",
    keywords: "clock time zone",
};

/// Minutes ahead of UTC, and somewhere that keeps that time.
const ZONES: [(i32, &str); 17] = [
    (-480, "Los Angeles"),
    (-420, "Denver"),
    (-360, "Chicago"),
    (-300, "New York"),
    (-180, "São Paulo"),
    (0, "UTC, London"),
    (60, "Paris, Lagos"),
    (120, "Cairo, Johannesburg"),
    (180, "Moscow, Nairobi"),
    (240, "Dubai"),
    (300, "Karachi"),
    (330, "India"),
    (420, "Bangkok, Jakarta"),
    (480, "Singapore, Beijing"),
    (540, "Tokyo"),
    (600, "Sydney"),
    (720, "Auckland"),
];

pub fn summary() -> String {
    time::offset_name(time::offset())
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<Time>::default() as Box<dyn Panel>)
}

#[derive(Default)]
struct Time {
    offset: i32,
    now: (String, String),
}

#[cfg(target_os = "linux")]
fn choose(offset: i32) -> Result<(), Error> {
    time::choose(offset)?;
    println!("[SETTINGS] zone = {}", time::offset_name(offset));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn choose(_offset: i32) -> Result<(), Error> {
    Ok(())
}

impl Panel for Time {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.offset = time::offset();
        self.now = time::now(self.offset);
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let (at, date) = &self.now;
        let mut sections = group(vec![Row::new(at, date.as_str())]);
        let zones = ZONES.iter().map(|&(offset, place)| {
            Row::new(place, time::offset_name(offset))
                .control(Control::Radio(offset == self.offset))
                .does(offset.to_string())
        });
        sections.push(Section::new("Time zone", zones.collect()));
        sections
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if let Ok(offset) = command.parse() {
            choose(offset)?;
        }
        Ok(Outcome::Stay)
    }
}
