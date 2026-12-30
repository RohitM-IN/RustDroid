//! Privacy: each kind of permission, which applications ask for it, and what each may do.
//!
//! Routes: `privacy`, `privacy/<permission>`, `privacy/<permission>/<application>`.

use rd_interfaces::permissions::{AppPermissions, Choice, NETWORK_STATE, STORAGE_INFO, State};
use rd_settings_kit::{
    Control, Entry, Error, Icon, Outcome, Panel, Row, Section, count, group, permission_name,
    permission_state,
};
use rd_ui::icons::AppIcon;

mod lock;

pub const ENTRY: Entry = Entry {
    title: "Privacy",
    icon: Icon::Privacy,
    route: "privacy",
    keywords: "permissions security pin screen lock password",
};

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use rd_interfaces::lock::{self, Answer, Secured, SetPin};
    use rd_interfaces::permissions::{List, NAME, Set};
    use rd_service::connect;

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(connect(NAME)?.invoke::<List>(&())?)
    }

    pub fn secured() -> Result<bool, Error> {
        Ok(connect(lock::NAME)?.invoke::<Secured>(&())?)
    }

    pub fn set_pin(present: &str, new: &str) -> Result<Answer, Error> {
        let answer = connect(lock::NAME)?.invoke::<SetPin>(&(present.into(), new.into()))?;
        println!("[SETTINGS] PIN: {answer:?}");
        Ok(answer)
    }

    pub fn set(uid: u32, permission: &str, choice: Choice) -> Result<(), Error> {
        println!("[SETTINGS] {permission} = {choice:?}");
        connect(NAME)?.invoke::<Set>(&(uid, permission.into(), choice))?;
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::*;

    pub fn permissions() -> Result<Vec<AppPermissions>, Error> {
        Ok(Vec::new())
    }

    pub fn secured() -> Result<bool, Error> {
        Ok(false)
    }

    pub fn set_pin(_present: &str, _new: &str) -> Result<rd_interfaces::lock::Answer, Error> {
        Ok(rd_interfaces::lock::Answer::Done)
    }

    pub fn set(_uid: u32, _permission: &str, _choice: Choice) -> Result<(), Error> {
        Ok(())
    }
}

pub fn summary() -> String {
    "Permission manager".into()
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    let mut parts = rest.split('/').filter(|p| !p.is_empty());
    let permission = parts.next().map(str::to_owned);
    if permission.as_deref() == Some("lock") {
        return Some(Box::<lock::Lock>::default());
    }
    let app = parts.next().map(str::to_owned);
    let apps = Vec::new();
    Some(match (permission, app) {
        (None, _) => Box::new(Kinds { apps }),
        (Some(permission), None) => Box::new(Askers { permission, apps }),
        (Some(permission), Some(app)) => Box::new(Choose {
            permission,
            app,
            apps,
        }),
    })
}

fn state_of(app: &AppPermissions, permission: &str) -> Option<State> {
    let found = app.permissions.iter().find(|(p, _)| p == permission);
    found.map(|(_, state)| *state)
}

/// The kinds of permission.
struct Kinds {
    apps: Vec<AppPermissions>,
}

impl Panel for Kinds {
    fn title(&self) -> String {
        "Permission manager".into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.apps = system::permissions()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let kinds = [
            (NETWORK_STATE, Icon::Network),
            (STORAGE_INFO, Icon::Storage),
        ];
        let rows = kinds.into_iter().map(|(permission, icon)| {
            let states: Vec<_> = self
                .apps
                .iter()
                .filter_map(|a| state_of(a, permission))
                .collect();
            let allowed = states.iter().filter(|s| **s == State::Granted).count();
            let subtitle = format!("{allowed} of {} allowed", count(states.len(), "app"));
            Row::new(permission_name(permission), subtitle)
                .icon(icon)
                .found_by("permission")
                .opens(format!("privacy/{permission}"))
        });
        let lock = Row::new("Screen lock", "PIN").opens("privacy/lock");
        let mut sections = group(rows.collect());
        sections.push(Section::new("Device", vec![lock.found_by("pin password")]));
        sections
    }
}

/// The applications that ask for one permission.
struct Askers {
    permission: String,
    apps: Vec<AppPermissions>,
}

impl Panel for Askers {
    fn title(&self) -> String {
        permission_name(&self.permission).into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.apps = system::permissions()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows: Vec<_> = self
            .apps
            .iter()
            .filter_map(|a| {
                let state = state_of(a, &self.permission)?;
                let route = format!("privacy/{}/{}", self.permission, a.id);
                let row = Row::new(&a.name, permission_state(state))
                    .icon(Icon::App(AppIcon::of(&a.id, &a.icon)));
                Some(row.opens(route))
            })
            .collect();
        if rows.is_empty() {
            group(vec![Row::new("No apps ask for this", "")])
        } else {
            group(rows)
        }
    }
}

/// What one application may do with one permission.
struct Choose {
    permission: String,
    app: String,
    apps: Vec<AppPermissions>,
}

const CHOICES: [(&str, &str, Choice); 3] = [
    ("Allow", "allow", Choice::Allow),
    ("Ask every time", "ask", Choice::Ask),
    ("Don't allow", "deny", Choice::Deny),
];

impl Panel for Choose {
    fn title(&self) -> String {
        permission_name(&self.permission).into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.apps = system::permissions()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let app = self.apps.iter().find(|a| a.id == self.app);
        let Some(state) = app.and_then(|a| state_of(a, &self.permission)) else {
            return group(vec![Row::new("Not installed", "")]);
        };
        let current = match state {
            State::Granted => Choice::Allow,
            State::Denied => Choice::Deny,
            State::Once | State::Undecided | State::Asking => Choice::Ask,
        };
        let rows = CHOICES.into_iter().map(|(title, command, choice)| {
            Row::new(title, "")
                .control(Control::Radio(choice == current))
                .does(command)
        });
        group(rows.collect())
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        let app = self.apps.iter().find(|a| a.id == self.app);
        let choice = CHOICES.iter().find(|(_, name, _)| *name == command);
        if let (Some(app), Some(&(_, _, choice))) = (app, choice) {
            system::set(app.uid, &self.permission, choice)?;
        }
        Ok(Outcome::Stay)
    }

    fn searchable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_choice_is_marked() {
        let page = Choose {
            permission: STORAGE_INFO.into(),
            app: "a.a".into(),
            apps: vec![AppPermissions {
                uid: 10_100,
                id: "a.a".into(),
                name: "A".into(),
                icon: String::new(),
                permissions: vec![(STORAGE_INFO.into(), State::Denied)],
            }],
        };
        let rows = page.sections().remove(0).rows;
        let chosen: Vec<_> = rows.iter().map(|r| r.control).collect();
        assert_eq!(chosen, [false, false, true].map(Control::Radio));
    }
}
