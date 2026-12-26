//! Display.

use rd_settings_kit::{Control, Entry, Error, Icon, Outcome, Panel, Row, Section};

pub const ENTRY: Entry = Entry {
    title: "Display",
    icon: Icon::Display,
    route: "display",
    keywords: "screen theme dark",
};

/// Whether the dark theme is chosen, which it is unless the light one was.
#[cfg(target_os = "linux")]
pub fn dark() -> Result<bool, Error> {
    use rd_interfaces::config::{Get, NAME, THEME};
    let chosen = rd_service::connect(NAME)?.invoke::<Get>(&THEME.into())?;
    Ok(chosen.as_deref() != Some("light"))
}

#[cfg(target_os = "linux")]
fn choose(dark: bool) -> Result<(), Error> {
    use rd_interfaces::config::{NAME, Set, THEME};
    let value = if dark { "dark" } else { "light" };
    rd_service::connect(NAME)?.invoke::<Set>(&(THEME.into(), value.into()))?;
    println!("[SETTINGS] theme = {value}");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn dark() -> Result<bool, Error> {
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
fn choose(_dark: bool) -> Result<(), Error> {
    Ok(())
}

pub fn summary() -> String {
    match dark() {
        Ok(true) => "Dark theme".into(),
        Ok(false) => "Light theme".into(),
        Err(_) => "Unknown".into(),
    }
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::new(Display { dark: true }) as Box<dyn Panel>)
}

struct Display {
    dark: bool,
}

impl Panel for Display {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.dark = dark()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let theme = Row::new("Dark theme", if self.dark { "On" } else { "Off" })
            .control(Control::Switch(self.dark))
            .does("theme")
            .found_by("light mode appearance colour");
        vec![Section::new("Appearance", vec![theme])]
    }

    fn act(&mut self, _command: &str) -> Result<Outcome, Error> {
        choose(!self.dark)?;
        Ok(Outcome::Stay)
    }
}
