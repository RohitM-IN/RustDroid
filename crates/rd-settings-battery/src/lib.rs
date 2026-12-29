//! Battery.

use rd_sdk::design::{self, item};
use rd_settings_kit::{Action, Entry, Error, Icon, Panel, Row, Section, group};

pub const ENTRY: Entry = Entry {
    title: "Battery",
    icon: Icon::Battery,
    route: "battery",
    keywords: "power charge charging",
};

use rd_interfaces::power::Battery;

#[cfg(target_os = "linux")]
fn battery() -> Result<Option<Battery>, Error> {
    use rd_interfaces::power::{NAME, Status};
    Ok(rd_service::connect(NAME)?.invoke::<Status>(&())?)
}

#[cfg(not(target_os = "linux"))]
fn battery() -> Result<Option<Battery>, Error> {
    Ok(None)
}

fn state(battery: Battery) -> &'static str {
    match (battery.charging, battery.plugged) {
        (true, _) => "Charging",
        (false, true) => "Plugged in",
        _ => "On battery",
    }
}

pub fn summary() -> String {
    match battery() {
        Ok(Some(b)) => format!("{}% · {}", b.percent, state(b)),
        Ok(None) => "No battery".into(),
        Err(_) => "Unknown".into(),
    }
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<Page>::default() as Box<dyn Panel>)
}

#[derive(Default)]
struct Page {
    battery: Option<Battery>,
}

impl Panel for Page {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.battery = battery()?;
        Ok(())
    }

    fn designed(&self) -> Option<design::Page<Option<Action>>> {
        let page = design::Page::new(ENTRY.title).back(None);
        Some(match self.battery {
            Some(b) => page
                .item(item(format!("{}%", b.percent)).detail(state(b)))
                .progress(u32::from(b.percent) * 10),
            None => page.empty("No battery", "This device runs from the mains"),
        })
    }

    fn sections(&self) -> Vec<Section> {
        let row = match self.battery {
            Some(b) => Row::new(format!("{}%", b.percent), state(b)).bar(b.percent.into(), 100),
            None => Row::new("No battery", ""),
        };
        group(vec![row])
    }
}
