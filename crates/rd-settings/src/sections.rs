//! The sections, the home page that lists them and the routes into their pages.
//!
//! A route is the section's name, then whatever the section makes of the rest.
//! **A new section is one line in [`SECTIONS`] and one in [`HOME`].**

use crate::about;
use rd_settings_apps as apps;
use rd_settings_battery as battery;
use rd_settings_display as display;
use rd_settings_kit::{Entry, Panel, Section};
use rd_settings_network as network;
use rd_settings_privacy as privacy;
use rd_settings_sensors as sensors;
use rd_settings_storage as storage;
use rd_settings_time as time;

struct Known {
    entry: Entry,
    summary: fn() -> String,
    open: fn(&str) -> Option<Box<dyn Panel>>,
}

macro_rules! known {
    ($section:ident) => {
        Known {
            entry: $section::ENTRY,
            summary: $section::summary,
            open: $section::open,
        }
    };
}

const SECTIONS: [Known; 9] = [
    known!(network),
    known!(apps),
    known!(privacy),
    known!(storage),
    known!(display),
    known!(battery),
    known!(sensors),
    known!(time),
    known!(about),
];

/// How the home page groups them.
const HOME: [&[&str]; 4] = [
    &["network"],
    &["apps", "privacy"],
    &["storage", "display", "battery"],
    &["time", "sensors", "about"],
];

/// The home page's route.
pub const ROOT: &str = "";

/// The page at a route.
pub fn open(route: &str) -> Option<Box<dyn Panel>> {
    if route == ROOT {
        return Some(Box::<Home>::default());
    }
    if route == "setup" {
        return Some(Box::<crate::setup::Setup>::default());
    }
    let (name, rest) = route.split_once('/').unwrap_or((route, ""));
    let section = SECTIONS.iter().find(|s| s.entry.route == name)?;
    (section.open)(rest)
}

/// Lists the sections. It asks each for one line and nothing more.
#[derive(Default)]
struct Home {
    groups: Vec<Section>,
}

impl Panel for Home {
    fn title(&self) -> String {
        "Settings".into()
    }

    fn load(&mut self) -> Result<(), rd_settings_kit::Error> {
        let row = |route: &&str| {
            let section = SECTIONS.iter().find(|s| s.entry.route == *route)?;
            Some(section.entry.row((section.summary)()))
        };
        self.groups = HOME
            .iter()
            .map(|routes| Section::new("", routes.iter().filter_map(row).collect()))
            .collect();
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        self.groups.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_settings_kit::Action;

    #[test]
    fn every_row_of_the_home_page_opens_a_page() {
        let mut home = open(ROOT).unwrap();
        home.load().unwrap();
        let rows: Vec<_> = home.sections().into_iter().flat_map(|s| s.rows).collect();
        assert_eq!(rows.len(), SECTIONS.len());
        for row in rows {
            let Some(Action::Open(route)) = row.action else {
                panic!("{} opens nothing", row.title);
            };
            assert!(open(&route).is_some(), "{route}");
        }
    }
}
