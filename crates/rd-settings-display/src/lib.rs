//! Display.

use rd_settings_kit::{Control, Entry, Error, Icon, Outcome, Panel, Row, Section};

pub const ENTRY: Entry = Entry {
    title: "Display",
    icon: Icon::Display,
    route: "display",
    keywords: "screen theme dark text contrast accessibility",
};

/// Whether the dark theme is chosen, which it is unless the light one was.
#[cfg(target_os = "linux")]
pub fn dark() -> Result<bool, Error> {
    Ok(!rd_ui::theme::current()?.is_light())
}

/// Whether larger text and more contrast are asked for.
#[cfg(target_os = "linux")]
fn eased() -> Result<(bool, bool), Error> {
    let theme = rd_ui::theme::current()?;
    Ok((theme.large_text(), theme.contrast))
}

/// Turns over what `command` names.
#[cfg(target_os = "linux")]
fn choose(command: &str) -> Result<(), Error> {
    use rd_ui::theme;
    let now = theme::current()?;
    let chosen = match command {
        "large" => now.with_large_text(!now.large_text()),
        "contrast" => now.with_contrast(!now.contrast),
        _ => now.with_light(!now.is_light()),
    };
    theme::choose(chosen)?;
    match command {
        "large" => println!("[SETTINGS] large text = {}", chosen.large_text()),
        "contrast" => println!("[SETTINGS] high contrast = {}", chosen.contrast),
        _ => {
            let mode = if chosen.is_light() { "light" } else { "dark" };
            println!("[SETTINGS] theme = {mode}");
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn dark() -> Result<bool, Error> {
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
fn eased() -> Result<(bool, bool), Error> {
    Ok((false, false))
}

#[cfg(not(target_os = "linux"))]
fn choose(_command: &str) -> Result<(), Error> {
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
        .then(|| Box::new(Display::default()) as Box<dyn Panel>)
}

#[derive(Default)]
struct Display {
    dark: bool,
    large: bool,
    contrast: bool,
}

impl Panel for Display {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.dark = dark()?;
        (self.large, self.contrast) = eased()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let theme = Row::new("Dark theme", if self.dark { "On" } else { "Off" })
            .control(Control::Switch(self.dark))
            .does("theme")
            .found_by("light mode appearance colour");
        let switch = |name, on: bool, does, words| {
            Row::new(name, if on { "On" } else { "Off" })
                .control(Control::Switch(on))
                .does(does)
                .found_by(words)
        };
        let large = switch(
            "Larger text",
            self.large,
            "large",
            "size font accessibility",
        );
        let contrast = switch(
            "High contrast",
            self.contrast,
            "contrast",
            "accessibility eyes",
        );
        vec![
            Section::new("Appearance", vec![theme]),
            Section::new("Easier to see", vec![large, contrast]),
        ]
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        choose(command)?;
        Ok(Outcome::Stay)
    }
}
