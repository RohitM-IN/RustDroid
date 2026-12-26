//! What each page of Settings lists. No drawing and no I/O, so it can be tested.
//!
//! A new setting is one [`Row`] in the function for its page. Layout, drawing, scrolling and
//! search follow from that.

use rd_interfaces::network::Interface;
use rd_interfaces::packages::Installed;
use rd_interfaces::permissions::{AppPermissions, Choice, NETWORK_STATE, STORAGE_INFO, State};
use rd_interfaces::storage::Volume;
use std::collections::{HashSet, VecDeque};

pub mod scroll;
pub mod view;

/// Where the data of a page comes from. Only what the page shows is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Network,
    Storage,
    Apps,
    Permissions,
    Boot,
}

pub const EVERY_SOURCE: [Source; 5] = [
    Source::Network,
    Source::Storage,
    Source::Apps,
    Source::Permissions,
    Source::Boot,
];

/// Everything the pages are made from, read as pages need it (see [`Page::needs`]).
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Page {
    Main,
    /// Finding a setting by name.
    Search,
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    Open(Page),
    /// Give a user's permission this setting.
    Set(u32, String, ChoiceKey),
    ForceStop(String),
    Uninstall(String),
    ToggleTheme,
}

/// A [`Choice`] that can be part of a cache key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChoiceKey {
    Allow,
    Ask,
    Deny,
}

impl From<ChoiceKey> for Choice {
    fn from(key: ChoiceKey) -> Self {
        match key {
            ChoiceKey::Allow => Self::Allow,
            ChoiceKey::Ask => Self::Ask,
            ChoiceKey::Deny => Self::Deny,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    None,
    Radio(bool),
    Switch(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    None,
    Network,
    Apps,
    Privacy,
    Storage,
    Display,
    About,
    /// The title's first letter, on this colour.
    Letter(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Row {
    pub title: String,
    pub subtitle: String,
    /// Other words someone may search for.
    pub keywords: &'static str,
    pub icon: Icon,
    pub control: Control,
    /// Used and total, drawn as a bar.
    pub bar: Option<(u64, u64)>,
    pub action: Option<Action>,
}

impl Row {
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            keywords: "",
            icon: Icon::None,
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

    fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    fn found_by(mut self, keywords: &'static str) -> Self {
        self.keywords = keywords;
        self
    }
}

/// Rows that belong together, drawn as one group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Empty for none.
    pub header: String,
    pub rows: Vec<Row>,
}

impl Section {
    fn new(header: &str, rows: Vec<Row>) -> Self {
        Self {
            header: header.into(),
            rows,
        }
    }
}

/// A page with one unnamed group.
fn group(rows: Vec<Row>) -> Vec<Section> {
    vec![Section::new("", rows)]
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
            Self::Search => "Search".into(),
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

    pub fn needs(&self) -> &'static [Source] {
        use Source::{Apps, Boot, Network, Permissions, Storage};
        match self {
            Self::Main => &[Network, Storage, Apps],
            Self::Search => &EVERY_SOURCE,
            Self::Network => &[Network],
            Self::Apps => &[Apps],
            Self::App(_) | Self::Choose(..) | Self::Privacy | Self::Permission(_) => {
                &[Apps, Permissions]
            }
            Self::Storage => &[Storage],
            Self::Display => &[],
            Self::About => &[Boot],
        }
    }

    pub fn sections(&self, data: &Data) -> Vec<Section> {
        match self {
            Self::Main => main(data),
            Self::Search => Vec::new(),
            Self::Network if data.interfaces.is_empty() => {
                group(vec![Row::new("No interfaces", "")])
            }
            Self::Network => vec![Section::new(
                "Interfaces",
                data.interfaces
                    .iter()
                    .map(|i| {
                        let state = if i.up { "Connected" } else { "Off" };
                        Row::new(&i.name, format!("{state} · {}", i.mac))
                            .found_by("ethernet mac address")
                    })
                    .collect(),
            )],
            Self::Apps => group(
                data.apps
                    .iter()
                    .map(|a| {
                        Row::new(&a.name, format!("Version {}", a.version))
                            .icon(Icon::Letter(0x2F_7DD1))
                            .opens(Self::App(a.id.clone()))
                    })
                    .collect(),
            ),
            Self::App(id) => app(data, id),
            Self::Choose(id, permission) => choose(data, id, permission),
            Self::Privacy => group(
                [
                    (NETWORK_STATE, Icon::Network),
                    (STORAGE_INFO, Icon::Storage),
                ]
                .into_iter()
                .map(|(permission, icon)| {
                    let asking: Vec<_> = data
                        .permissions
                        .iter()
                        .flat_map(|a| a.permissions.iter())
                        .filter(|(p, _)| p == permission)
                        .collect();
                    let allowed = asking.iter().filter(|(_, s)| *s == State::Granted).count();
                    let subtitle = format!("{allowed} of {} allowed", count(asking.len(), "app"));
                    Row::new(label(permission), subtitle)
                        .icon(icon)
                        .found_by("permission")
                        .opens(Self::Permission(permission.into()))
                })
                .collect(),
            ),
            Self::Permission(permission) => {
                let rows: Vec<_> = data
                    .permissions
                    .iter()
                    .filter_map(|a| {
                        let (_, state) = state_of(data, &a.id, permission)?;
                        let page = Self::Choose(a.id.clone(), permission.clone());
                        let row = Row::new(&a.name, said(state)).icon(Icon::Letter(0x2F_7DD1));
                        Some(row.opens(page))
                    })
                    .collect();
                if rows.is_empty() {
                    group(vec![Row::new("No apps ask for this", "")])
                } else {
                    group(rows)
                }
            }
            Self::Storage => group(
                data.volumes
                    .iter()
                    .map(|v| {
                        let free = v.available_bytes >> 20;
                        let total = v.total_bytes >> 20;
                        let text = format!("{free} MB free of {total}");
                        let mut row = Row::new(&v.mount_point, text).found_by("space memory disk");
                        row.bar = Some((total.saturating_sub(free), total));
                        row
                    })
                    .collect(),
            ),
            Self::Display => {
                let mut row = Row::new("Dark theme", if data.dark { "On" } else { "Off" })
                    .found_by("light mode appearance colour");
                row.control = Control::Switch(data.dark);
                vec![Section::new(
                    "Appearance",
                    vec![row.does(Action::ToggleTheme)],
                )]
            }
            Self::About => vec![Section::new(
                "Device",
                vec![
                    Row::new("Device name", &data.os.0),
                    Row::new("Version", &data.os.1).found_by("software update"),
                    Row::new("Boot number", &data.boot),
                ],
            )],
        }
    }
}

fn main(data: &Data) -> Vec<Section> {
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
    let row =
        |title: &str, subtitle: &str, icon, page| Row::new(title, subtitle).icon(icon).opens(page);
    vec![
        Section::new(
            "",
            vec![
                row("Network & internet", network, Icon::Network, Page::Network)
                    .found_by("wifi ethernet connection"),
            ],
        ),
        Section::new(
            "",
            vec![
                row(
                    "Apps",
                    &count(data.apps.len(), "app"),
                    Icon::Apps,
                    Page::Apps,
                )
                .found_by("uninstall force stop"),
                row(
                    "Privacy",
                    "Permission manager",
                    Icon::Privacy,
                    Page::Privacy,
                )
                .found_by("permissions security"),
            ],
        ),
        Section::new(
            "",
            vec![
                row("Storage", &free, Icon::Storage, Page::Storage).found_by("space memory"),
                row("Display", theme, Icon::Display, Page::Display).found_by("screen theme dark"),
            ],
        ),
        Section::new(
            "",
            vec![
                row("About phone", &data.os.0, Icon::About, Page::About).found_by("version system"),
            ],
        ),
    ]
}

/// The application's page: what can be done to it, what it may do, and its version.
fn app(data: &Data, id: &str) -> Vec<Section> {
    let Some(app) = data.apps.iter().find(|a| a.id == id) else {
        return group(vec![Row::new("Not installed", "")]);
    };
    let remove = if app.system {
        Row::new("System app", "It cannot be uninstalled")
    } else {
        Row::new("Uninstall", "").does(Action::Uninstall(id.into()))
    };
    let stop = Row::new("Force stop", "").does(Action::ForceStop(id.into()));
    let mut sections = group(vec![stop, remove]);
    let permissions: Vec<_> = app
        .permissions
        .iter()
        .filter_map(|permission| {
            let (_, state) = state_of(data, id, permission)?;
            let page = Page::Choose(id.into(), permission.clone());
            Some(Row::new(label(permission), said(state)).opens(page))
        })
        .collect();
    if !permissions.is_empty() {
        sections.push(Section::new("Permissions", permissions));
    }
    let version = Row::new("Version", app.version.to_string());
    sections.push(Section::new("About", vec![version]));
    sections
}

fn choose(data: &Data, id: &str, permission: &str) -> Vec<Section> {
    let Some((uid, state)) = state_of(data, id, permission) else {
        return group(vec![Row::new("Not installed", "")]);
    };
    group(
        [
            ("Allow", ChoiceKey::Allow, state == State::Granted),
            (
                "Ask every time",
                ChoiceKey::Ask,
                matches!(state, State::Once | State::Undecided | State::Asking),
            ),
            ("Don't allow", ChoiceKey::Deny, state == State::Denied),
        ]
        .into_iter()
        .map(|(title, choice, chosen)| {
            let mut row = Row::new(title, "").does(Action::Set(uid, permission.into(), choice));
            row.control = Control::Radio(chosen);
            row
        })
        .collect(),
    )
}

/// The most results worth listing.
const RESULTS: usize = 50;

/// Every setting on every page, found by walking the pages from the main one. A result only
/// ever opens a page: nothing is changed by choosing it.
pub fn search(query: &str, data: &Data) -> Vec<Section> {
    let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    // Matches in the title come first.
    let (mut first, mut then) = (Vec::new(), Vec::new());
    let mut seen = HashSet::from([Page::Main]);
    let mut found = HashSet::new();
    let mut pages = VecDeque::from([(Page::Main, String::new(), Icon::None)]);
    while let Some((page, path, inherited)) = pages.pop_front() {
        for row in page.sections(data).into_iter().flat_map(|s| s.rows) {
            let icon = if row.icon == Icon::None {
                inherited
            } else {
                row.icon
            };
            let target = match &row.action {
                Some(Action::Open(next)) => next.clone(),
                _ => page.clone(),
            };
            // The choices on a permission's page are not settings of their own.
            if let Some(Action::Open(next)) = &row.action
                && !matches!(next, Page::Choose(..))
                && seen.insert(next.clone())
            {
                let below = if path.is_empty() {
                    row.title.clone()
                } else {
                    format!("{path} › {}", row.title)
                };
                pages.push_back((next.clone(), below, icon));
            }
            let title = row.title.to_lowercase();
            let all = format!("{title} {} {}", row.keywords, path.to_lowercase());
            if !words.iter().all(|w| all.contains(w.as_str()))
                || !found.insert((row.title.clone(), target.clone()))
            {
                continue;
            }
            let place = if path.is_empty() { "Settings" } else { &path };
            let result = Row::new(&row.title, place).icon(icon).opens(target);
            if words.iter().any(|w| title.contains(w.as_str())) {
                first.push(result);
            } else {
                then.push(result);
            }
        }
    }
    first.append(&mut then);
    first.truncate(RESULTS);
    if first.is_empty() {
        first.push(Row::new("No settings found", ""));
    }
    group(first)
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

    fn rows(page: &Page, data: &Data) -> Vec<Row> {
        page.sections(data)
            .into_iter()
            .flat_map(|s| s.rows)
            .collect()
    }

    #[test]
    fn an_application_leads_to_its_permission_choices() {
        let data = data();
        let page = rows(&Page::App("a.a".into()), &data);
        let titles: Vec<_> = page.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Force stop", "Uninstall", "Storage space", "Version"]
        );
        assert_eq!(
            page[2].action,
            Some(Action::Open(Page::Choose(
                "a.a".into(),
                STORAGE_INFO.into()
            )))
        );

        let choices = rows(&Page::Choose("a.a".into(), STORAGE_INFO.into()), &data);
        let chosen: Vec<_> = choices.iter().map(|i| i.control).collect();
        assert_eq!(chosen, [false, false, true].map(Control::Radio));
    }

    #[test]
    fn search_reaches_every_page_and_changes_nothing() {
        let data = data();
        let found = |query| -> Vec<Row> {
            search(query, &data)
                .into_iter()
                .flat_map(|s| s.rows)
                .collect()
        };
        let dark = found("DARK the");
        assert_eq!(dark[0].title, "Dark theme");
        assert_eq!(dark[0].subtitle, "Display");
        assert_eq!(dark[0].action, Some(Action::Open(Page::Display)));
        // Two levels down.
        assert!(
            found("uninstall")
                .iter()
                .any(|r| r.action == Some(Action::Open(Page::App("a.a".into()))))
        );
        assert_eq!(found("zzz")[0].title, "No settings found");
        assert!(found("  ").is_empty());
    }
}
