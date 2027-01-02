//! Apps: what is installed, and what can be done to each.

mod install;

use rd_interfaces::config::DefaultApp;
use rd_interfaces::packages::Installed;
use rd_interfaces::permissions::{AppPermissions, Choice, INTERNET, State};
use rd_settings_kit::{
    Control, Entry, Error, Icon, Outcome, Panel, Row, Section, count, group, permission_name,
    permission_row, permission_state, permission_switch, picked_permission,
};
use rd_ui::icons::AppIcon;

pub const ENTRY: Entry = Entry {
    title: "Apps",
    icon: Icon::Apps,
    route: "apps",
    keywords: "uninstall force stop install package",
};

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use rd_interfaces::config::{self, DefaultApp};
    use rd_interfaces::{apps, notifications, packages, permissions};
    use rd_service::connect;
    use rustix::fs::{MemfdFlags, memfd_create};
    use std::fs::File;
    use std::io::Write;
    use std::os::fd::AsFd;

    pub fn defaults() -> Vec<DefaultApp> {
        let key = config::DEFAULT_APPS.to_owned();
        let kept = connect(config::NAME).and_then(|mut c| Ok(c.invoke::<config::Get>(&key)?));
        DefaultApp::read(&kept.ok().flatten().unwrap_or_default())
    }

    pub fn keep_defaults(all: &[DefaultApp]) -> Result<(), Error> {
        let args = (config::DEFAULT_APPS.to_owned(), DefaultApp::write(all));
        connect(config::NAME)?.invoke::<config::Set>(&args)?;
        println!("[SETTINGS] default apps: {}", all.len());
        Ok(())
    }

    pub fn installed() -> Result<Vec<Installed>, Error> {
        Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
    }

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(connect(permissions::NAME)?.invoke::<permissions::List>(&())?)
    }

    pub fn allow(uid: u32, permission: &str, choice: Choice) -> Result<(), Error> {
        println!("[SETTINGS] {permission} = {choice:?}");
        let args = (uid, permission.into(), choice);
        connect(permissions::NAME)?.invoke::<permissions::Set>(&args)?;
        Ok(())
    }

    pub fn size(id: &str) -> Option<(u64, u64)> {
        let mut apps = connect(apps::NAME).ok()?;
        apps.invoke::<apps::Size>(&id.to_owned()).ok()
    }

    /// Whether its notifications are turned off.
    pub fn blocked(id: &str) -> bool {
        let asked = connect(notifications::NAME)
            .and_then(|mut n| Ok(n.invoke::<notifications::Blocked>(&id.to_owned())?));
        asked.unwrap_or(false)
    }

    pub fn block(id: &str, blocked: bool) -> Result<(), Error> {
        let args = (id.to_owned(), blocked);
        connect(notifications::NAME)?.invoke::<notifications::Block>(&args)?;
        println!("[SETTINGS] notifications of {id} blocked: {blocked}");
        Ok(())
    }

    pub fn install(package: &[u8]) -> Result<(), Error> {
        // Memory of its own, which nothing else can change on the way.
        let mut file = File::from(memfd_create("package", MemfdFlags::CLOEXEC)?);
        file.write_all(package)?;
        let installed = connect(packages::NAME)?
            .invoke_with_files::<packages::Install>(&(), &[file.as_fd()])?;
        println!("[SETTINGS] installed {}", installed.id);
        Ok(())
    }

    pub fn stop(id: &str) -> Result<(), Error> {
        connect(apps::NAME)?.invoke::<apps::Stop>(&id.to_owned())?;
        println!("[SETTINGS] stopped {id}");
        Ok(())
    }

    pub fn uninstall(id: &str) -> Result<(), Error> {
        connect(packages::NAME)?.invoke::<packages::Remove>(&id.to_owned())?;
        println!("[SETTINGS] uninstalled {id}");
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::*;

    pub fn defaults() -> Vec<DefaultApp> {
        Vec::new()
    }

    pub fn keep_defaults(_all: &[DefaultApp]) -> Result<(), Error> {
        Ok(())
    }

    pub fn installed() -> Result<Vec<Installed>, Error> {
        Ok(Vec::new())
    }

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(Vec::new())
    }

    pub fn allow(_uid: u32, _permission: &str, _choice: Choice) -> Result<(), Error> {
        Ok(())
    }

    pub fn size(_id: &str) -> Option<(u64, u64)> {
        None
    }

    pub fn blocked(_id: &str) -> bool {
        false
    }

    pub fn block(_id: &str, _blocked: bool) -> Result<(), Error> {
        Ok(())
    }

    pub fn install(_package: &[u8]) -> Result<(), Error> {
        Ok(())
    }

    pub fn stop(_id: &str) -> Result<(), Error> {
        Ok(())
    }

    pub fn uninstall(_id: &str) -> Result<(), Error> {
        Ok(())
    }
}

pub fn summary() -> String {
    system::installed().map_or_else(|_| "Unknown".into(), |a| count(a.len(), "app"))
}

/// `""` is the list, and an application's ID its page.
pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    // An application's ID has a dot in it, so these are not taken for one.
    Some(if rest == "install" {
        Box::<install::Packages>::default()
    } else if let Some(path) = rest.strip_prefix("install/") {
        Box::new(install::Package::new(path))
    } else if rest.is_empty() {
        Box::<List>::default()
    } else {
        Box::new(App {
            id: rest.into(),
            ..App::default()
        })
    })
}

#[derive(Default)]
struct List {
    apps: Vec<Installed>,
    /// What files are opened with without asking.
    defaults: Vec<DefaultApp>,
}

impl Panel for List {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.apps = system::installed()?;
        self.defaults = system::defaults();
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows = self.apps.iter().map(|a| {
            Row::new(&a.name, format!("Version {}", a.version))
                .icon(Icon::App(AppIcon::of(&a.id, &a.icon)))
                .opens(format!("apps/{}", a.id))
        });
        let mut sections = group(rows.collect());
        let install = Row::new("Install a package", "From downloads or the SD card")
            .icon(Icon::Apps)
            .opens("apps/install");
        sections.push(Section::new("", vec![install]));
        // Last, so that the applications stay where they are.
        if !self.defaults.is_empty() {
            sections.push(Section::new("Default apps", self.default_rows()));
        }
        sections
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if let Some(at) = command.strip_prefix("default ")
            && let Ok(at) = at.parse::<usize>()
            && at < self.defaults.len()
        {
            self.defaults.remove(at);
            system::keep_defaults(&self.defaults)?;
        }
        Ok(Outcome::Stay)
    }
}

impl List {
    fn default_rows(&self) -> Vec<Row> {
        let name = |id: &str| {
            let found = self.apps.iter().find(|a| a.id == id);
            found.map_or_else(|| id.to_owned(), |a| a.name.clone())
        };
        let rows = self.defaults.iter().enumerate().map(|(at, d)| {
            let title = format!(".{} files from {}", d.ending, name(&d.from));
            let opens = format!("Open with {}. Tap to be asked again", name(&d.to));
            Row::new(title, opens).does(format!("default {at}"))
        });
        rows.collect()
    }
}

#[derive(Default)]
struct App {
    id: String,
    installed: Option<Installed>,
    /// Where each of its permissions stands.
    permissions: Vec<(String, State)>,
    /// The bytes it takes: itself, and what it has saved.
    size: Option<(u64, u64)>,
    /// Its notifications are turned off.
    blocked: bool,
}

/// A number of bytes, in the unit that suits it.
fn bytes(count: u64) -> String {
    match count {
        0..1024 => format!("{count} bytes"),
        1024..0x10_0000 => format!("{} KB", count >> 10),
        _ => format!("{:.1} MB", count as f64 / f64::from(1 << 20)),
    }
}

impl Panel for App {
    fn title(&self) -> String {
        let name = self.installed.as_ref().map(|a| a.name.clone());
        name.unwrap_or_else(|| "App".into())
    }

    fn load(&mut self) -> Result<(), Error> {
        self.installed = system::installed()?.into_iter().find(|a| a.id == self.id);
        let found = system::permissions()?.into_iter().find(|a| a.id == self.id);
        self.permissions = found.map_or_else(Vec::new, |a| a.permissions);
        self.size = system::size(&self.id);
        self.blocked = system::blocked(&self.id);
        Ok(())
    }

    /// What can be done to it, what it may do, and its version.
    fn sections(&self) -> Vec<Section> {
        let Some(app) = &self.installed else {
            return group(vec![Row::new("Not installed", "")]);
        };
        let remove = if app.system {
            Row::new("System app", "It cannot be uninstalled")
        } else {
            Row::new("Uninstall", "").does("uninstall")
        };
        let notify = Row::new("Notifications", if self.blocked { "Off" } else { "On" })
            .control(Control::Switch(!self.blocked))
            .does("notify");
        let stop = Row::new("Force stop", "").does("stop");
        let mut sections = group(vec![stop, remove, notify]);
        let permissions: Vec<_> = self
            .permissions
            .iter()
            .map(|(permission, state)| {
                let row = Row::new(permission_name(permission), permission_state(*state));
                if permission == INTERNET {
                    permission_switch(row, permission, *state)
                } else {
                    permission_row(row, permission, *state)
                }
            })
            .collect();
        if !permissions.is_empty() {
            sections.push(Section::new("Permissions", permissions));
        }
        let version = Row::new("Version", app.version.to_string());
        let mut about = vec![version];
        if app.shared_files {
            about.push(Row::new("Shared files", "Shared folder and SD card"));
        }
        if let Some((app, data)) = self.size {
            let saved = format!("{} saved data", bytes(data));
            about.push(Row::new(
                "Space used",
                format!("{} app, {saved}", bytes(app)),
            ));
        }
        sections.push(Section::new("About", about));
        sections
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        match command {
            "stop" => system::stop(&self.id)?,
            "notify" => {
                system::block(&self.id, !self.blocked)?;
                self.blocked = !self.blocked;
            }
            "uninstall" => {
                system::uninstall(&self.id)?;
                return Ok(Outcome::Leave);
            }
            _ => {
                if let Some((permission, choice)) = picked_permission(command)
                    && let Some(app) = &self.installed
                {
                    system::allow(app.uid, permission, choice)?;
                    // The network is given as it starts, so it must start again.
                    if permission == INTERNET {
                        system::stop(&self.id)?;
                    }
                }
            }
        }
        Ok(Outcome::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::permissions::STORAGE_INFO;

    #[test]
    fn an_application_leads_to_its_permission_choices() {
        let app = App {
            id: "a.a".into(),
            installed: Some(Installed {
                id: "a.a".into(),
                name: "A".into(),
                icon: String::new(),
                version: 1,
                uid: 10_100,
                permissions: vec![STORAGE_INFO.into()],
                system: false,
                shared_files: false,
                internet: false,
                takes_text: false,
                takes_files: false,
                file_types: Vec::new(),
                looks_only: false,
            }),
            permissions: vec![(STORAGE_INFO.into(), State::Denied)],
            size: None,
            blocked: false,
        };
        let rows: Vec<_> = app.sections().into_iter().flat_map(|s| s.rows).collect();
        let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Force stop",
                "Uninstall",
                "Notifications",
                "Storage space",
                "Version"
            ]
        );
        assert_eq!(
            picked_permission(&rows[3].choices[0].1),
            Some((STORAGE_INFO, Choice::Allow))
        );
    }
}
