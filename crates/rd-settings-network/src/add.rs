//! Joining a network by typing what it is called, as a hidden one has to be.

use crate::wifi;
use rd_interfaces::network::Security;
use rd_settings_kit::{Error, Outcome, Panel, Row, Section, group};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Password,
}

/// What can be chosen, with the command for each.
const KINDS: [(Security, &str); 3] = [
    (Security::Open, "open"),
    (Security::Wpa2, "wpa2"),
    (Security::Wpa3, "wpa3"),
];

pub struct Page {
    name: String,
    security: Security,
    password: String,
    typing: Option<Field>,
    /// Why it was not tried.
    said: &'static str,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            name: String::new(),
            security: Security::Wpa2,
            password: String::new(),
            typing: None,
            said: "",
        }
    }
}

impl Page {
    fn wrong(&self) -> Option<&'static str> {
        if self.name.is_empty() || self.name.len() > 32 {
            return Some("A network name is 1 to 32 characters");
        }
        let short = !(8..=63).contains(&self.password.len());
        (self.security != Security::Open && short).then_some("A password is 8 to 63 characters")
    }
}

impl Panel for Page {
    fn title(&self) -> String {
        "Add network".into()
    }

    fn sections(&self) -> Vec<Section> {
        let or_unset = |text: &str| {
            if text.is_empty() {
                "Not set".to_owned()
            } else {
                text.to_owned()
            }
        };
        let choices = KINDS.map(|(kind, command)| (wifi::named(kind).into(), command.into()));
        let chosen = KINDS.iter().position(|(kind, _)| *kind == self.security);
        let mut rows = vec![
            Row::new("Network name", or_unset(&self.name)).does("name"),
            Row::new("Security", wifi::named(self.security))
                .choose(chosen.unwrap_or(0), choices.into()),
        ];
        if self.security != Security::Open {
            let hidden = "\u{2022}".repeat(self.password.chars().count());
            rows.push(Row::new("Password", or_unset(&hidden)).does("password"));
        }
        rows.push(Row::new("Save", "").does("save"));
        if !self.said.is_empty() {
            rows.push(Row::new(self.said, ""));
        }
        group(rows)
    }

    fn secret(&self) -> bool {
        self.typing != Some(Field::Name)
    }

    fn prompt(&self) -> Option<&'static str> {
        self.typing.map(|field| match field {
            Field::Name => "Network name",
            Field::Password => "Password",
        })
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        (self.said, self.typing) = ("", None);
        match command {
            "name" => self.typing = Some(Field::Name),
            "password" => self.typing = Some(Field::Password),
            "save" => match self.wrong() {
                Some(why) => self.said = why,
                None => {
                    let open = self.security == Security::Open;
                    let password = (!open).then_some(self.password.as_str());
                    wifi::add(&self.name, self.security, password)?;
                    return Ok(Outcome::Leave);
                }
            },
            other => {
                if let Some((kind, _)) = KINDS.iter().find(|(_, c)| *c == other) {
                    self.security = *kind;
                }
            }
        }
        Ok(Outcome::Stay)
    }

    fn enter(&mut self, text: &str) -> Result<Outcome, Error> {
        match self.typing.take() {
            Some(Field::Name) => self.name = text.to_owned(),
            Some(Field::Password) => self.password = text.to_owned(),
            None => {}
        }
        Ok(Outcome::Stay)
    }

    /// What is typed here is not a setting to search for.
    fn searchable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_tried_until_what_is_typed_can_be() {
        let mut page = Page::default();
        page.act("save").unwrap();
        assert_eq!(page.said, "A network name is 1 to 32 characters");
        page.act("name").unwrap();
        assert!(!page.secret());
        page.enter("attic").unwrap();
        page.act("wpa3").unwrap();
        page.act("password").unwrap();
        assert!(page.secret());
        page.enter("short").unwrap();
        page.act("save").unwrap();
        assert_eq!(page.said, "A password is 8 to 63 characters");
        page.act("open").unwrap();
        assert_eq!(page.wrong(), None);
    }
}
