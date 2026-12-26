//! What each page of Settings lists. No drawing and no I/O, so it can be tested.

use crate::SCREEN;
use rd_interfaces::network::Interface;
use rd_interfaces::packages::Installed;
use rd_interfaces::permissions::{AppPermissions, Choice, NETWORK_STATE, STORAGE_INFO, State};
use rd_interfaces::storage::Volume;
use rd_interfaces::window::BAR_HEIGHT;
use rd_ui::Rect;

/// The title and back button stay; the rows below scroll.
pub const HEADER: u32 = 280;
pub const VIEWPORT: u32 = SCREEN.1 - BAR_HEIGHT - HEADER;
pub const BACK: Rect = Rect::new(36, 48, 88, 88);
/// From the top of one row to the top of the next.
const GAP: u32 = 8;

/// Everything the pages are made from, read when a page is opened.
#[derive(Default)]
pub struct Data {
    pub os: (String, String),
    pub boot: String,
    pub interfaces: Vec<Interface>,
    pub volumes: Vec<Volume>,
    pub apps: Vec<Installed>,
    pub permissions: Vec<AppPermissions>,
    pub dark: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Main,
    Network,
    Apps,
    /// One application, by ID.
    App(String),
    /// What one application may do with one permission.
    Choose(String, String),
    Privacy,
    /// The applications that ask for one permission.
    Permission(String),
    Storage,
    Display,
    About,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Open(Page),
    /// Give a user's permission this setting.
    Set(u32, String, Choice),
    ForceStop(String),
    Uninstall(String),
    ToggleTheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    None,
    Radio(bool),
    Switch(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    pub subtitle: String,
    /// A coloured round icon holding the title's first letter.
    pub icon: Option<u32>,
    pub control: Control,
    /// Used and total, drawn as a bar.
    pub bar: Option<(u64, u64)>,
    pub action: Option<Action>,
}

impl Item {
    fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            icon: None,
            control: Control::None,
            bar: None,
            action: None,
        }
    }

    fn does(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }

    fn opens(self, page: Page) -> Self {
        self.does(Action::Open(page))
    }

    fn icon(mut self, colour: u32) -> Self {
        self.icon = Some(colour);
        self
    }

    pub const fn height(&self) -> u32 {
        if self.bar.is_some() { 144 } else { 112 }
    }
}

fn label(permission: &str) -> &'static str {
    match permission {
        NETWORK_STATE => "Network connections",
        STORAGE_INFO => "Storage space",
        _ => "Unknown",
    }
}

fn said(state: State) -> &'static str {
    match state {
        State::Granted => "Allowed",
        State::Once => "Allowed this time",
        State::Denied => "Not allowed",
        State::Undecided | State::Asking => "Ask every time",
    }
}

fn state_of(data: &Data, id: &str, permission: &str) -> Option<(u32, State)> {
    let app = data.permissions.iter().find(|a| a.id == id)?;
    let found = app.permissions.iter().find(|(p, _)| p == permission)?;
    Some((app.uid, found.1))
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl Page {
    pub fn title(&self, data: &Data) -> String {
        let app = |id: &str| {
            let found = data.apps.iter().find(|a| a.id == id);
            found.map_or_else(|| "App".into(), |a| a.name.clone())
        };
        match self {
            Self::Main => "Settings".into(),
            Self::Network => "Network & internet".into(),
            Self::Apps => "Apps".into(),
            Self::App(id) => app(id),
            Self::Choose(_, permission) => label(permission).into(),
            Self::Privacy => "Permission manager".into(),
            Self::Permission(permission) => label(permission).into(),
            Self::Storage => "Storage".into(),
            Self::Display => "Display".into(),
            Self::About => "About phone".into(),
        }
    }

    pub fn items(&self, data: &Data) -> Vec<Item> {
        match self {
            Self::Main => main(data),
            Self::Network if data.interfaces.is_empty() => {
                vec![Item::new("No interfaces", "")]
            }
            Self::Network => data
                .interfaces
                .iter()
                .map(|i| {
                    let state = if i.up { "Connected" } else { "Off" };
                    Item::new(&i.name, format!("{state} · {}", i.mac))
                })
                .collect(),
            Self::Apps => data
                .apps
                .iter()
                .map(|a| {
                    Item::new(&a.name, format!("Version {}", a.version))
                        .icon(0x2F_7DD1)
                        .opens(Self::App(a.id.clone()))
                })
                .collect(),
            Self::App(id) => app(data, id),
            Self::Choose(id, permission) => choose(data, id, permission),
            Self::Privacy => [(NETWORK_STATE, 0x2F_7DD1), (STORAGE_INFO, 0x2F_9E6B)]
                .into_iter()
                .map(|(permission, colour)| {
                    let asking: Vec<_> = data
                        .permissions
                        .iter()
                        .flat_map(|a| a.permissions.iter())
                        .filter(|(p, _)| p == permission)
                        .collect();
                    let allowed = asking.iter().filter(|(_, s)| *s == State::Granted).count();
                    let subtitle = format!("{allowed} of {} allowed", count(asking.len(), "app"));
                    Item::new(label(permission), subtitle)
                        .icon(colour)
                        .opens(Self::Permission(permission.into()))
                })
                .collect(),
            Self::Permission(permission) => {
                let rows: Vec<_> = data
                    .permissions
                    .iter()
                    .filter_map(|a| {
                        let (_, state) = state_of(data, &a.id, permission)?;
                        let page = Self::Choose(a.id.clone(), permission.clone());
                        Some(Item::new(&a.name, said(state)).icon(0x2F_7DD1).opens(page))
                    })
                    .collect();
                if rows.is_empty() {
                    vec![Item::new("No apps ask for this", "")]
                } else {
                    rows
                }
            }
            Self::Storage => data
                .volumes
                .iter()
                .map(|v| {
                    let free = v.available_bytes >> 20;
                    let total = v.total_bytes >> 20;
                    let mut item = Item::new(&v.mount_point, format!("{free} MB free of {total}"));
                    item.bar = Some((total.saturating_sub(free), total));
                    item
                })
                .collect(),
            Self::Display => {
                let mut item = Item::new("Dark theme", if data.dark { "On" } else { "Off" });
                item.control = Control::Switch(data.dark);
                vec![item.does(Action::ToggleTheme)]
            }
            Self::About => vec![
                Item::new("Device name", &data.os.0),
                Item::new("Version", &data.os.1),
                Item::new("Boot number", &data.boot),
            ],
        }
    }
}

fn main(data: &Data) -> Vec<Item> {
    let connected = data.interfaces.iter().any(|i| i.up);
    let free = data.volumes.iter().find(|v| v.mount_point == "/data");
    let free = free.map_or_else(String::new, |v| {
        format!("{} MB free", v.available_bytes >> 20)
    });
    let network = if connected { "Connected" } else { "Offline" };
    let theme = if data.dark {
        "Dark theme"
    } else {
        "Light theme"
    };
    let apps = count(data.apps.len(), "app");
    [
        (
            "Network & internet",
            network.to_owned(),
            0x2F_7DD1,
            Page::Network,
        ),
        ("Apps", apps, 0x2F_9E6B, Page::Apps),
        (
            "Privacy",
            "Permission manager".into(),
            0x7C_5CD6,
            Page::Privacy,
        ),
        ("Storage", free, 0xC2_417A, Page::Storage),
        ("Display", theme.into(), 0xD9_5B35, Page::Display),
        ("About phone", data.os.0.clone(), 0x6A_6478, Page::About),
    ]
    .into_iter()
    .map(|(title, subtitle, colour, page)| Item::new(title, subtitle).icon(colour).opens(page))
    .collect()
}

/// The application's page: its version, what it may do, and what can be done to it.
fn app(data: &Data, id: &str) -> Vec<Item> {
    let Some(app) = data.apps.iter().find(|a| a.id == id) else {
        return vec![Item::new("Not installed", "")];
    };
    let mut items = vec![Item::new("Version", app.version.to_string())];
    for permission in &app.permissions {
        if let Some((_, state)) = state_of(data, id, permission) {
            let page = Page::Choose(id.into(), permission.clone());
            items.push(Item::new(label(permission), said(state)).opens(page));
        }
    }
    items.push(Item::new("Force stop", "").does(Action::ForceStop(id.into())));
    items.push(if app.system {
        Item::new("System app", "It cannot be uninstalled")
    } else {
        Item::new("Uninstall", "").does(Action::Uninstall(id.into()))
    });
    items
}

fn choose(data: &Data, id: &str, permission: &str) -> Vec<Item> {
    let Some((uid, state)) = state_of(data, id, permission) else {
        return vec![Item::new("Not installed", "")];
    };
    [
        ("Allow", Choice::Allow, state == State::Granted),
        (
            "Ask every time",
            Choice::Ask,
            matches!(state, State::Once | State::Undecided | State::Asking),
        ),
        ("Don't allow", Choice::Deny, state == State::Denied),
    ]
    .into_iter()
    .map(|(title, choice, chosen)| {
        let mut item = Item::new(title, "").does(Action::Set(uid, permission.into(), choice));
        item.control = Control::Radio(chosen);
        item
    })
    .collect()
}

/// How tall all the rows are together.
pub fn height(items: &[Item]) -> u32 {
    items.iter().map(|i| i.height() + GAP).sum()
}

/// Where each row is, from the top of the scrolled content.
pub fn rows(items: &[Item]) -> impl Iterator<Item = (Rect, &Item)> {
    items.iter().scan(0, |y, item| {
        let area = Rect::new(36, *y, 648, item.height());
        *y += item.height() + GAP;
        Some((area, item))
    })
}

/// The row under a point of the screen, when scrolled this far.
pub fn row_at(items: &[Item], x: i32, y: i32, scroll: u32) -> Option<&Item> {
    let inside = y
        .checked_sub(HEADER as i32)
        .filter(|y| (0..VIEWPORT as i32).contains(y))?;
    let found = rows(items).find(|(area, _)| area.contains(x, inside + scroll as i32));
    found.map(|(_, item)| item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data {
            apps: vec![Installed {
                id: "a.a".into(),
                name: "A".into(),
                version: 1,
                uid: 10_100,
                permissions: vec![STORAGE_INFO.into()],
                system: false,
            }],
            permissions: vec![AppPermissions {
                uid: 10_100,
                id: "a.a".into(),
                name: "A".into(),
                permissions: vec![(STORAGE_INFO.into(), State::Denied)],
            }],
            ..Data::default()
        }
    }

    #[test]
    fn rows_are_found_where_they_are_drawn() {
        let data = data();
        let items = Page::Main.items(&data);
        let at = |y, scroll| row_at(&items, 360, y, scroll).map(|i| i.title.as_str());
        assert_eq!(at(336, 0), Some("Network & internet"));
        assert_eq!(at(456, 0), Some("Apps"));
        assert_eq!(at(336, 120), Some("Apps"));
        assert_eq!(at(100, 0), None);
    }

    #[test]
    fn an_application_leads_to_its_permission_choices() {
        let data = data();
        let page = Page::App("a.a".into()).items(&data);
        let titles: Vec<_> = page.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Version", "Storage space", "Force stop", "Uninstall"]
        );
        assert_eq!(
            page[1].action,
            Some(Action::Open(Page::Choose(
                "a.a".into(),
                STORAGE_INFO.into()
            )))
        );

        let choices = Page::Choose("a.a".into(), STORAGE_INFO.into()).items(&data);
        let chosen: Vec<_> = choices.iter().map(|i| i.control).collect();
        assert_eq!(chosen, [false, false, true].map(Control::Radio));
    }
}
