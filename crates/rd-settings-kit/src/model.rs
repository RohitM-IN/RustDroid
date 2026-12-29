//! What a page is made of: groups of rows, and what choosing a row does.

use rd_ui::icons::AppIcon;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    /// Show the page at this route.
    Open(String),
    /// Ask the page itself to do something, by a name of its own.
    Do(String),
}

/// What sits at the right end of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    None,
    Radio(bool),
    Switch(bool),
}

/// The picture at the left end of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    None,
    Network,
    Apps,
    Privacy,
    Storage,
    Display,
    Time,
    About,
    Battery,
    Sensors,
    /// An application's, as the launcher shows it.
    App(AppIcon),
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

    /// Choosing it shows the page at `route`.
    pub fn opens(mut self, route: impl Into<String>) -> Self {
        self.action = Some(Action::Open(route.into()));
        self
    }

    /// Choosing it asks the page to do `command`.
    pub fn does(mut self, command: impl Into<String>) -> Self {
        self.action = Some(Action::Do(command.into()));
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    pub fn control(mut self, control: Control) -> Self {
        self.control = control;
        self
    }

    pub fn bar(mut self, used: u64, total: u64) -> Self {
        self.bar = Some((used, total));
        self
    }

    pub fn found_by(mut self, keywords: &'static str) -> Self {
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
    pub fn new(header: &str, rows: Vec<Row>) -> Self {
        Self {
            header: header.into(),
            rows,
        }
    }
}

/// A page with one unnamed group.
pub fn group(rows: Vec<Row>) -> Vec<Section> {
    vec![Section::new("", rows)]
}
