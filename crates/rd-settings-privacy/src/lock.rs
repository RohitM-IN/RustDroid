//! Setting, changing and removing the PIN that unlocking asks for.

use super::*;
use rd_interfaces::lock::{Answer, PIN_DIGITS};

/// What the next thing typed is.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
enum Step {
    /// Nothing is being typed.
    #[default]
    Idle,
    /// The present PIN, before changing it, or before removing it.
    Present {
        removing: bool,
    },
    New {
        present: String,
    },
    Again {
        present: String,
        new: String,
    },
}

#[derive(Default)]
pub struct Lock {
    secured: bool,
    step: Step,
    /// What came of the last attempt.
    said: String,
}

impl Lock {
    fn replace(&mut self, present: &str, new: &str) -> Result<(), Error> {
        self.said = match system::set_pin(present, new)? {
            Answer::Done if new.is_empty() => "PIN removed".into(),
            Answer::Done => "PIN set".into(),
            Answer::Wrong => "That was not the PIN".into(),
            Answer::Wait(seconds) => format!("Too many tries: wait {seconds} s"),
        };
        self.step = Step::Idle;
        Ok(())
    }
}

impl Panel for Lock {
    fn title(&self) -> String {
        "Screen lock".into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.secured = system::secured()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let mut rows = if self.secured {
            vec![
                Row::new("Change PIN", "").does("change"),
                Row::new("Remove PIN", "Unlock by swiping").does("remove"),
            ]
        } else {
            vec![Row::new("Set a PIN", "Unlocking swipes only").does("set")]
        };
        if !self.said.is_empty() {
            rows.push(Row::new(&self.said, ""));
        }
        group(rows)
    }

    fn digits(&self) -> bool {
        true
    }

    fn prompt(&self) -> Option<&'static str> {
        match self.step {
            Step::Idle => None,
            Step::Present { .. } => Some("Present PIN"),
            Step::New { .. } => Some("New PIN"),
            Step::Again { .. } => Some("New PIN again"),
        }
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        self.said.clear();
        self.step = match command {
            "set" => Step::New {
                present: String::new(),
            },
            _ => Step::Present {
                removing: command == "remove",
            },
        };
        Ok(Outcome::Stay)
    }

    fn enter(&mut self, text: &str) -> Result<Outcome, Error> {
        let text = text.to_owned();
        match std::mem::take(&mut self.step) {
            Step::Idle => {}
            Step::Present { removing: true } => self.replace(&text, "")?,
            Step::Present { removing: false } => self.step = Step::New { present: text },
            Step::New { present } => {
                let digits = text.bytes().all(|b| b.is_ascii_digit());
                if digits && PIN_DIGITS.contains(&text.len()) {
                    self.said.clear();
                    self.step = Step::Again { present, new: text };
                } else {
                    self.said = format!(
                        "A PIN is {} to {} digits",
                        PIN_DIGITS.start(),
                        PIN_DIGITS.end()
                    );
                    self.step = Step::New { present };
                }
            }
            Step::Again { present, new } if new == text => self.replace(&present, &new)?,
            Step::Again { .. } => self.said = "The two did not match".into(),
        }
        self.load()?;
        Ok(Outcome::Stay)
    }

    /// What is typed here is not a setting to search for.
    fn searchable(&self) -> bool {
        false
    }
}
