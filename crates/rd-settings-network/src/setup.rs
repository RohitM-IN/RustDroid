//! One network's address, name servers and proxy, set by hand.

use rd_interfaces::network::{Manual, Proxy, Setup};
use rd_settings_kit::{Error, Outcome, Panel, Row, Section};
use std::net::Ipv4Addr;

#[cfg(target_os = "linux")]
mod service {
    use super::*;
    use rd_interfaces::network::{Configure, NAME, ReadSetup};
    use rd_service::connect;

    pub fn read(network: &Option<String>) -> Result<Setup, Error> {
        Ok(connect(NAME)?.invoke::<ReadSetup>(network)?)
    }

    pub fn write(network: &Option<String>, setup: Setup) -> Result<(), Error> {
        Ok(connect(NAME)?.invoke::<Configure>(&(network.clone(), setup))?)
    }
}

#[cfg(not(target_os = "linux"))]
mod service {
    use super::*;

    pub fn read(_network: &Option<String>) -> Result<Setup, Error> {
        Ok(Setup::default())
    }

    pub fn write(_network: &Option<String>, _setup: Setup) -> Result<(), Error> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Address,
    Prefix,
    Gateway,
    FirstDns,
    SecondDns,
    Host,
    Port,
    Bypass,
}

const ADDRESS: [Field; 5] = [
    Field::Address,
    Field::Prefix,
    Field::Gateway,
    Field::FirstDns,
    Field::SecondDns,
];
const PROXY: [Field; 3] = [Field::Host, Field::Port, Field::Bypass];

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Address => "IP address",
            Self::Prefix => "Prefix length",
            Self::Gateway => "Gateway",
            Self::FirstDns => "DNS 1",
            Self::SecondDns => "DNS 2",
            Self::Host => "Proxy host name",
            Self::Port => "Proxy port",
            Self::Bypass => "Bypass proxy for",
        }
    }
}

/// What has been typed, which need not make sense until it is saved.
#[derive(Debug, Default, PartialEq)]
struct Draft {
    fixed: bool,
    proxied: bool,
    /// One for each [`Field`].
    text: [String; 8],
}

impl Draft {
    fn new(setup: &Setup) -> Self {
        let mut draft = Self {
            fixed: setup.manual.is_some(),
            proxied: setup.proxy.is_some(),
            text: Default::default(),
        };
        draft.text[Field::Prefix as usize] = "24".into();
        draft.start_from(setup.manual.as_ref());
        if let Some(proxy) = &setup.proxy {
            draft.text[Field::Host as usize] = proxy.host.clone();
            draft.text[Field::Port as usize] = proxy.port.to_string();
            draft.text[Field::Bypass as usize] = proxy.bypass.join(",");
        }
        draft
    }

    /// Fills the address's fields with these, if there are any.
    fn start_from(&mut self, manual: Option<&Manual>) {
        let Some(manual) = manual else {
            return;
        };
        let shown = |a: Option<&Ipv4Addr>| a.map(Ipv4Addr::to_string).unwrap_or_default();
        self.text[Field::Address as usize] = manual.address.to_string();
        self.text[Field::Prefix as usize] = manual.prefix.to_string();
        self.text[Field::Gateway as usize] = shown(manual.gateway.as_ref());
        self.text[Field::FirstDns as usize] = shown(manual.dns.first());
        self.text[Field::SecondDns as usize] = shown(manual.dns.get(1));
    }

    fn get(&self, field: Field) -> &str {
        &self.text[field as usize]
    }

    /// What it says, or why it cannot be used.
    fn setup(&self) -> Result<Setup, &'static str> {
        let address = |field| {
            let text = self.get(field);
            let read = || text.parse::<Ipv4Addr>();
            (!text.is_empty())
                .then(read)
                .transpose()
                .map_err(|_| "An address is four numbers, such as 192.168.1.20")
        };
        let manual = if self.fixed {
            let dns = [address(Field::FirstDns)?, address(Field::SecondDns)?];
            let manual = Manual {
                address: address(Field::Address)?.ok_or("An IP address is needed")?,
                prefix: self
                    .get(Field::Prefix)
                    .parse()
                    .map_err(|_| "The prefix length is 1 to 30")?,
                gateway: address(Field::Gateway)?,
                dns: dns.into_iter().flatten().collect(),
            };
            manual.check()?;
            Some(manual)
        } else {
            None
        };
        let proxy = if self.proxied {
            let bypass = self.get(Field::Bypass).split(',').map(str::trim);
            let proxy = Proxy {
                host: self.get(Field::Host).to_owned(),
                port: self
                    .get(Field::Port)
                    .parse()
                    .map_err(|_| "The port is 1 to 65535")?,
                bypass: bypass
                    .filter(|b| !b.is_empty())
                    .map(str::to_owned)
                    .collect(),
            };
            proxy.check()?;
            Some(proxy)
        } else {
            None
        };
        Ok(Setup { manual, proxy })
    }
}

pub struct Page {
    /// A Wi-Fi network by name, or the wired one.
    network: Option<String>,
    /// Read once, so that what is typed is not read over.
    draft: Option<Draft>,
    typing: Option<Field>,
    /// What came of saving.
    said: &'static str,
}

impl Page {
    pub fn new(network: Option<&str>) -> Self {
        Self {
            network: network.map(str::to_owned),
            draft: None,
            typing: None,
            said: "",
        }
    }
}

fn choice(title: &str, names: [&str; 2], second: bool, commands: [&str; 2]) -> Row {
    let chosen = usize::from(second);
    let pairs = names.iter().zip(commands);
    let choices = pairs.map(|(n, c)| ((*n).to_owned(), c.to_owned()));
    Row::new(title, names[chosen]).choose(chosen, choices.collect())
}

impl Panel for Page {
    fn title(&self) -> String {
        self.network
            .clone()
            .unwrap_or_else(|| "Wired network".into())
    }

    fn load(&mut self) -> Result<(), Error> {
        if self.draft.is_none() {
            let mut draft = Draft::new(&service::read(&self.network)?);
            if !draft.fixed {
                let using = crate::wifi::using(self.network.as_deref())?;
                draft.start_from(using.as_ref());
            }
            self.draft = Some(draft);
        }
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let Some(draft) = &self.draft else {
            return Vec::new();
        };
        let typed = |field: &Field| {
            let value = draft.get(*field);
            let value = if value.is_empty() { "Not set" } else { value };
            Row::new(field.label(), value).does(format!("{}", *field as usize))
        };
        let names = ["Automatic (DHCP)", "Static"];
        let mut ip = vec![choice(
            "IP settings",
            names,
            draft.fixed,
            ["dhcp", "static"],
        )];
        if draft.fixed {
            ip.extend(ADDRESS.iter().map(typed));
        }
        let names = ["None", "Manual"];
        let mut proxy = vec![choice("Proxy", names, draft.proxied, ["direct", "proxy"])];
        if draft.proxied {
            proxy.extend(PROXY.iter().map(typed));
        }
        let mut save = vec![Row::new("Save", "").does("save")];
        if !self.said.is_empty() {
            save.push(Row::new(self.said, ""));
        }
        vec![
            Section::new("IP", ip),
            Section::new("Proxy", proxy),
            Section::new("", save),
        ]
    }

    fn secret(&self) -> bool {
        false
    }

    /// Everything but names is typed on the number pad, which has the dot.
    fn digits(&self) -> bool {
        !matches!(self.typing, None | Some(Field::Host | Field::Bypass))
    }

    fn prompt(&self) -> Option<&'static str> {
        self.typing.map(Field::label)
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        let Some(draft) = &mut self.draft else {
            return Ok(Outcome::Stay);
        };
        (self.said, self.typing) = ("", None);
        match command {
            "dhcp" | "static" => draft.fixed = command == "static",
            "direct" | "proxy" => draft.proxied = command == "proxy",
            "save" => match draft.setup() {
                Ok(setup) => {
                    service::write(&self.network, setup)?;
                    return Ok(Outcome::Leave);
                }
                Err(why) => self.said = why,
            },
            number => {
                let mut fields = ADDRESS.into_iter().chain(PROXY);
                self.typing = fields.find(|f| number.parse() == Ok(*f as usize));
            }
        }
        Ok(Outcome::Stay)
    }

    fn enter(&mut self, text: &str) -> Result<Outcome, Error> {
        if let (Some(field), Some(draft)) = (self.typing.take(), &mut self.draft) {
            draft.text[field as usize] = text.trim().to_owned();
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

    /// A page as it is once read, without a service to read it from.
    fn loaded(network: Option<&str>) -> Page {
        let mut page = Page::new(network);
        page.draft = Some(Draft::new(&Setup::default()));
        page
    }

    #[test]
    fn what_is_typed_becomes_a_setup() {
        let mut page = loaded(None);
        page.act("static").unwrap();
        page.act("proxy").unwrap();
        let typed = [
            (Field::Address, "192.168.1.20"),
            (Field::Gateway, "192.168.1.1"),
            (Field::FirstDns, "1.1.1.1"),
            (Field::Host, "proxy.lan"),
            (Field::Port, "3128"),
            (Field::Bypass, "a.lan, b.lan"),
        ];
        for (field, text) in typed {
            page.act(&format!("{}", field as usize)).unwrap();
            assert_eq!(page.prompt(), Some(field.label()));
            page.enter(text).unwrap();
            assert_eq!(page.prompt(), None);
        }
        let setup = page.draft.as_ref().unwrap().setup().unwrap();
        assert_eq!(setup.manual.as_ref().unwrap().prefix, 24);
        assert_eq!(setup.proxy.as_ref().unwrap().bypass, ["a.lan", "b.lan"]);
        assert_eq!(Draft::new(&setup).setup(), Ok(setup));
    }

    #[test]
    fn what_makes_no_sense_is_said_and_not_saved() {
        let mut page = loaded(Some("Home"));
        page.act("static").unwrap();
        page.act("save").unwrap();
        assert_eq!(page.said, "An IP address is needed");
    }
}
