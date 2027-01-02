//! What a new or reset device walks through before it is used: one page that changes with each
//! step, and opens the usual pages for what they already do. Every step can be passed by.

use rd_settings_kit::{Error, Outcome, Panel, Row, Section};

/// Countries offered, with the time zone each is given, in minutes ahead of UTC.
const COUNTRIES: [(&str, i32); 12] = [
    ("Australia", 600),
    ("Brazil", -180),
    ("China", 480),
    ("Egypt", 120),
    ("France", 60),
    ("Germany", 60),
    ("India", 330),
    ("Japan", 540),
    ("Nigeria", 60),
    ("United Arab Emirates", 240),
    ("United Kingdom", 0),
    ("United States", -300),
];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Step {
    #[default]
    Language,
    Country,
    Wifi,
    Time,
    Lock,
}

impl Step {
    const ALL: [Self; 5] = [
        Self::Language,
        Self::Country,
        Self::Wifi,
        Self::Time,
        Self::Lock,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Language => "Welcome",
            Self::Country => "Country or region",
            Self::Wifi => "Join Wi-Fi",
            Self::Time => "Date & time",
            Self::Lock => "Screen lock",
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::Error;
    use rd_interfaces::config::{self, Set};
    use rd_interfaces::{apps, lock};
    use rd_service::connect;

    fn keep(key: &str, value: &str) -> Result<(), Error> {
        connect(config::NAME)?.invoke::<Set>(&(key.into(), value.into()))?;
        Ok(())
    }

    pub fn secured() -> Result<bool, Error> {
        Ok(connect(lock::NAME)?.invoke::<lock::Secured>(&())?)
    }

    pub fn region(name: &str, offset: i32) -> Result<(), Error> {
        keep(config::REGION, name)?;
        rd_ui::time::choose(offset)?;
        println!("[SETUP] region = {name}");
        Ok(())
    }

    /// Keeps that setup is over, and goes home.
    pub fn finish() -> Result<(), Error> {
        keep(config::SETUP_DONE, "yes")?;
        println!("[SETUP] done");
        connect(apps::NAME)?.invoke::<apps::Home>(&())?;
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::Error;

    pub fn secured() -> Result<bool, Error> {
        Ok(false)
    }

    pub fn region(_name: &str, _offset: i32) -> Result<(), Error> {
        Ok(())
    }

    pub fn finish() -> Result<(), Error> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Setup {
    step: Step,
    secured: bool,
}

impl Setup {
    fn next(&mut self) -> Result<Outcome, Error> {
        let at = Step::ALL.iter().position(|&s| s == self.step).unwrap_or(0);
        match Step::ALL.get(at + 1) {
            Some(&step) => {
                self.step = step;
                println!("[SETUP] step: {}", step.title());
                Ok(Outcome::Stay)
            }
            // Going home puts Settings back to its first page.
            None => {
                system::finish()?;
                Ok(Outcome::Stay)
            }
        }
    }
}

impl Panel for Setup {
    fn title(&self) -> String {
        self.step.title().into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.secured = system::secured()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let on = |label: &str| Section::new("", vec![Row::new(label, "").does("next")]);
        match self.step {
            Step::Language => vec![
                Section::new("Language", vec![Row::new("English", "More are to come")]),
                on("Start"),
            ],
            Step::Country => {
                let rows = COUNTRIES.iter().enumerate().map(|(at, &(name, offset))| {
                    let zone = rd_ui::time::offset_name(offset);
                    Row::new(name, zone).does(format!("country {at}"))
                });
                vec![Section::new("", rows.collect()), on("Skip")]
            }
            Step::Wifi => {
                let wifi =
                    Row::new("Choose a network", "Or stay on what is connected").opens("network");
                vec![Section::new("", vec![wifi]), on("Next")]
            }
            Step::Time => {
                let zone = rd_ui::time::offset_name(rd_ui::time::offset());
                let time = Row::new("Check date and time", zone).opens("time");
                vec![Section::new("", vec![time]), on("Next")]
            }
            Step::Lock => {
                let how = if self.secured {
                    "A PIN is set"
                } else {
                    "Anyone can open the device"
                };
                let lock = Row::new("Set a PIN", how).opens("privacy/lock");
                let last = if self.secured {
                    "Finish"
                } else {
                    "Skip and finish"
                };
                vec![Section::new("", vec![lock]), on(last)]
            }
        }
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if command == "next" {
            return self.next();
        }
        let chosen = command
            .strip_prefix("country ")
            .and_then(|at| COUNTRIES.get(at.parse::<usize>().ok()?));
        if let Some(&(name, offset)) = chosen {
            system::region(name, offset)?;
            return self.next();
        }
        Ok(Outcome::Stay)
    }

    fn searchable(&self) -> bool {
        false
    }
}
