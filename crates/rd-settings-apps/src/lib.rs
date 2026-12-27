//! Apps: what is installed, and what can be done to each.

use rd_interfaces::packages::Installed;
use rd_interfaces::permissions::{AppPermissions, State};
use rd_settings_kit::{
    Entry, Error, Icon, Outcome, Panel, Row, Section, count, group, permission_name,
    permission_state,
};
use rd_ui::icons::AppIcon;

pub const ENTRY: Entry = Entry {
    title: "Apps",
    icon: Icon::Apps,
    route: "apps",
    keywords: "uninstall force stop",
};

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use rd_interfaces::{apps, packages, permissions};
    use rd_service::connect;

    pub fn installed() -> Result<Vec<Installed>, Error> {
        Ok(connect(packages::NAME)?.invoke::<packages::List>(&())?)
    }

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(connect(permissions::NAME)?.invoke::<permissions::List>(&())?)
    }

    pub fn size(id: &str) -> Option<(u64, u64)> {
        let mut apps = connect(apps::NAME).ok()?;
        apps.invoke::<apps::Size>(&id.to_owned()).ok()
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

    pub fn installed() -> Result<Vec<Installed>, Error> {
        Ok(Vec::new())
    }

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(Vec::new())
    }

    pub fn size(_id: &str) -> Option<(u64, u64)> {
        None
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
    Some(if rest.is_empty() {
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
}

impl Panel for List {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.apps = system::installed()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows = self.apps.iter().map(|a| {
            Row::new(&a.name, format!("Version {}", a.version))
                .icon(Icon::App(AppIcon::of(&a.id, &a.icon)))
                .opens(format!("apps/{}", a.id))
        });
        group(rows.collect())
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
        let mut sections = group(vec![Row::new("Force stop", "").does("stop"), remove]);
        // The choice itself is the privacy section's page.
        let permissions: Vec<_> = self
            .permissions
            .iter()
            .map(|(permission, state)| {
                let route = format!("privacy/{permission}/{}", self.id);
                Row::new(permission_name(permission), permission_state(*state)).opens(route)
            })
            .collect();
        if !permissions.is_empty() {
            sections.push(Section::new("Permissions", permissions));
        }
        let version = Row::new("Version", app.version.to_string());
        let mut about = vec![version];
        if app.shared_files {
            about.push(Row::new("Shared files", "Can read, change and delete them"));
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
            "uninstall" => {
                system::uninstall(&self.id)?;
                return Ok(Outcome::Leave);
            }
            _ => {}
        }
        Ok(Outcome::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::permissions::STORAGE_INFO;
    use rd_settings_kit::Action;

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
            }),
            permissions: vec![(STORAGE_INFO.into(), State::Denied)],
            size: None,
        };
        let rows: Vec<_> = app.sections().into_iter().flat_map(|s| s.rows).collect();
        let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Force stop", "Uninstall", "Storage space", "Version"]
        );
        assert_eq!(
            rows[2].action,
            Some(Action::Open("privacy/storage-info/a.a".into()))
        );
    }
}
