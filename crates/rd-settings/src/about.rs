//! About phone. Part of Settings itself, not a section of its own crate: it is the device's
//! own information.

use rd_common::{OS_NAME, OS_VERSION};
use rd_settings_kit::{Entry, Error, Icon, Panel, Row, Section};

pub const ENTRY: Entry = Entry {
    title: "About phone",
    icon: Icon::About,
    route: "about",
    keywords: "version system",
};

#[cfg(target_os = "linux")]
fn boot_number() -> Result<String, Error> {
    use rd_interfaces::config::{Get, NAME};
    let count = rd_service::connect(NAME)?.invoke::<Get>(&"boot.count".into())?;
    Ok(count.unwrap_or_else(|| "-".into()))
}

#[cfg(not(target_os = "linux"))]
fn boot_number() -> Result<String, Error> {
    Ok("-".into())
}

pub fn summary() -> String {
    OS_NAME.into()
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<About>::default() as Box<dyn Panel>)
}

#[derive(Default)]
struct About {
    boot: String,
}

impl Panel for About {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.boot = boot_number()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows = vec![
            Row::new("Device name", OS_NAME),
            Row::new("Version", OS_VERSION).found_by("software update"),
            Row::new("Boot number", &self.boot),
        ];
        vec![Section::new("Device", rows)]
    }
}
