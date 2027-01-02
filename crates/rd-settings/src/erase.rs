//! Factory reset, asked for twice, or for the PIN if the screen has one.

use rd_settings_kit::{Error, Outcome, Panel, Row, Section};

#[cfg(target_os = "linux")]
mod system {
    use super::Error;
    use rd_interfaces::{apps, lock};
    use rd_service::connect;

    pub fn secured() -> Result<bool, Error> {
        Ok(connect(lock::NAME)?.invoke::<lock::Secured>(&())?)
    }

    /// Fails unless this is the PIN, which it leaves as it was.
    pub fn check(pin: &str) -> Result<(), Error> {
        connect(lock::NAME)?.invoke::<lock::SetPin>(&(pin.into(), pin.into()))?;
        Ok(())
    }

    pub fn erase() -> Result<(), Error> {
        println!("[SETTINGS] erasing all data");
        connect(apps::NAME)?.invoke::<apps::Erase>(&())?;
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::Error;

    pub fn secured() -> Result<bool, Error> {
        Ok(false)
    }

    pub fn check(_pin: &str) -> Result<(), Error> {
        Ok(())
    }

    pub fn erase() -> Result<(), Error> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Erase {
    secured: bool,
    /// Asked once already.
    sure: bool,
    wrong: bool,
}

impl Panel for Erase {
    fn title(&self) -> String {
        "Erase all data".into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.secured = system::secured()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let lost = vec![
            Row::new("Everything on this device", "Apps, settings and files"),
            Row::new(
                "The SD card is kept",
                "Erase it on a computer if you need to",
            ),
        ];
        let next = if self.secured {
            let how = if self.wrong {
                "That is not the PIN"
            } else {
                "Type it to erase everything"
            };
            Row::new("Enter your PIN", how)
        } else if self.sure {
            Row::new("Tap again to erase", "This cannot be undone").does("erase")
        } else {
            Row::new("Erase everything", "This cannot be undone").does("sure")
        };
        vec![
            Section::new("Will be erased", lost),
            Section::new("", vec![next]),
        ]
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        match command {
            "sure" => self.sure = true,
            "erase" if !self.secured && self.sure => system::erase()?,
            _ => {}
        }
        Ok(Outcome::Stay)
    }

    fn digits(&self) -> bool {
        true
    }

    fn prompt(&self) -> Option<&'static str> {
        self.secured.then_some("PIN")
    }

    fn enter(&mut self, text: &str) -> Result<Outcome, Error> {
        self.wrong = system::check(text).is_err();
        if !self.wrong {
            system::erase()?;
        }
        Ok(Outcome::Stay)
    }

    fn searchable(&self) -> bool {
        false
    }
}
