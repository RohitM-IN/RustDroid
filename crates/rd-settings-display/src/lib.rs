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
    Ok(!rd_ui::theme::current()?.is_light())
}

#[cfg(target_os = "linux")]
fn choose(dark: bool) -> Result<(), Error> {
    use rd_ui::theme::{self, Theme};
    let chosen: Theme = theme::current()?.with_light(!dark);
    theme::choose(chosen)?;
    println!("[SETTINGS] theme = {}", if dark { "dark" } else { "light" });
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
