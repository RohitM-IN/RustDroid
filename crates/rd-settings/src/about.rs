//! About phone. Part of Settings itself, not a section of its own crate: it is the device's
//! own information.

use rd_common::{OS_NAME, OS_VERSION};
use rd_settings_kit::{Control, Entry, Error, Icon, Outcome, Panel, Row, Section};

pub const ENTRY: Entry = Entry {
    title: "About phone",
    icon: Icon::About,
    route: "about",
    keywords: "version system developer debugging",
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

#[cfg(target_os = "linux")]
fn debugging() -> Result<bool, Error> {
    use rd_interfaces::config::{DEBUGGING, Get, NAME};
    let set = rd_service::connect(NAME)?.invoke::<Get>(&DEBUGGING.into())?;
    Ok(set.as_deref() == Some("on"))
}

#[cfg(target_os = "linux")]
fn set_debugging(on: bool) -> Result<(), Error> {
    use rd_interfaces::config::{DEBUGGING, NAME, Set};
    let value = if on { "on" } else { "off" };
    rd_service::connect(NAME)?.invoke::<Set>(&(DEBUGGING.into(), value.into()))?;
    println!("[SETTINGS] debugging = {value}");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn debugging() -> Result<bool, Error> {
    Ok(false)
}

#[cfg(not(target_os = "linux"))]
fn set_debugging(_on: bool) -> Result<(), Error> {
    Ok(())
}

pub fn summary() -> String {
    OS_NAME.into()
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    if rest.is_empty() {
        return Some(Box::<About>::default());
    }
    if rest == "erase" {
        return Some(Box::<crate::erase::Erase>::default());
    }
    crate::reports::open(rest)
}

#[derive(Default)]
struct About {
    boot: String,
    debugging: bool,
}

impl Panel for About {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.boot = boot_number()?;
        self.debugging = debugging()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows = vec![
            Row::new("Device name", OS_NAME),
            Row::new("Version", OS_VERSION).found_by("software update"),
            Row::new("Boot number", &self.boot),
        ];
        let debug = Row::new("Debugging", "Let a connected computer control this device")
            .control(Control::Switch(self.debugging))
            .found_by("developer usb cable rdb adb")
            .does("debugging");
        vec![
            Section::new("Device", rows),
            Section::new(
                "Developer",
                vec![
                    debug,
                    Row::new("Crash reports", "What ended when it should not have")
                        .opens("about/crashes"),
                    Row::new("System log", "What programs have noted").opens("about/log"),
                ],
            ),
            Section::new(
                "Reset",
                vec![
                    Row::new("Erase all data", "Factory reset")
                        .found_by("wipe factory reset")
                        .opens("about/erase"),
                ],
            ),
        ]
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if command == "debugging" {
            set_debugging(!self.debugging)?;
        }
        Ok(Outcome::Stay)
    }
}
