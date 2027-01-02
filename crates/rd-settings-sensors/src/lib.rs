//! Sensors.

use rd_settings_kit::{Entry, Error, Icon, Panel, Row, Section};

pub const ENTRY: Entry = Entry {
    title: "Sensors",
    icon: Icon::Sensors,
    route: "sensors",
    keywords: "accelerometer light motion proximity",
};

use rd_interfaces::sensors::{Kind, Reading, Readings, proximity};

#[cfg(target_os = "linux")]
fn readings() -> Result<Readings, Error> {
    use rd_interfaces::sensors::{NAME, Read};
    Ok(rd_service::connect(NAME)?.invoke::<Read>(&())?)
}

#[cfg(not(target_os = "linux"))]
fn readings() -> Result<Readings, Error> {
    Ok(Readings {
        readings: Vec::new(),
        recorded: false,
    })
}

pub fn summary() -> String {
    match readings() {
        Ok(found) if found.recorded => "Recorded values".into(),
        Ok(found) if found.readings.is_empty() => "None".into(),
        Ok(found) => found
            .readings
            .iter()
            .map(|r| name(r.kind))
            .collect::<Vec<_>>()
            .join(", "),
        Err(_) => "Unknown".into(),
    }
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<Page>::default() as Box<dyn Panel>)
}

/// Thousandths as a number with one place.
fn shown(value: i32) -> String {
    format!("{:.1}", f64::from(value) / 1000.0)
}

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Accelerometer => "Accelerometer",
        Kind::Light => "Light",
        Kind::Proximity => "Proximity",
    }
}

fn row(reading: &Reading) -> Row {
    let values: Vec<String> = reading.values.iter().map(|&v| shown(v)).collect();
    let value = match reading.kind {
        Kind::Accelerometer => format!("{} m/s² (x, y, z)", values.join(", ")),
        Kind::Light => format!("{} lux", values.join(", ")),
        Kind::Proximity if reading.values == [proximity(true)] => "Near".into(),
        Kind::Proximity => "Far".into(),
    };
    Row::new(name(reading.kind), value)
}

#[derive(Default)]
struct Page {
    rows: Vec<Row>,
    recorded: bool,
}

impl Panel for Page {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        let found = readings()?;
        self.rows = found.readings.iter().map(row).collect();
        self.recorded = found.recorded;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let mut rows = self.rows.clone();
        if rows.is_empty() {
            rows.push(Row::new("No sensors", ""));
        }
        rows.push(Row::new("Read again", "").does("read"));
        let header = if self.recorded {
            "Recorded values: there is no sensor"
        } else {
            ""
        };
        vec![Section::new(header, rows)]
    }
}
