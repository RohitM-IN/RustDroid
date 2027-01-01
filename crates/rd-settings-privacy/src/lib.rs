//! Privacy: each kind of permission, which applications ask for it, and what each may do.
//!
//! Routes: `privacy` and `privacy/<permission>`.

use rd_interfaces::permissions::{
    AppPermissions, Choice, INTERNET, NETWORK_STATE, STORAGE_INFO, State,
};
use rd_settings_kit::{
    Entry, Error, Icon, Outcome, Panel, Row, Section, count, group, permission_name,
    permission_row, permission_state, permission_switch, picked_permission,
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

    pub fn stop(id: &str) -> Result<(), Error> {
        connect(rd_interfaces::apps::NAME)?.invoke::<rd_interfaces::apps::Stop>(&id.to_owned())?;
        println!("[SETTINGS] stopped {id}");
        Ok(())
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

    pub fn stop(_id: &str) -> Result<(), Error> {
        Ok(())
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
    let apps = Vec::new();
    Some(match permission {
        None => Box::new(Kinds { apps }),
        Some(permission) => Box::new(Askers { permission, apps }),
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
            (INTERNET, Icon::Network),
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
                let row = Row::new(&a.name, permission_state(state))
                    .icon(Icon::App(AppIcon::of(&a.id, &a.icon)));
                Some(if self.permission == INTERNET {
                    permission_switch(row, &a.id, state)
                } else {
                    permission_row(row, &a.id, state)
                })
            })
            .collect();
        if rows.is_empty() {
            group(vec![Row::new("No apps ask for this", "")])
        } else {
            group(rows)
        }
    }

    fn act(&mut self, command: &str) -> Result<Outcome, Error> {
        if let Some((id, choice)) = picked_permission(command)
            && let Some(app) = self.apps.iter().find(|a| a.id == id)
        {
            system::set(app.uid, &self.permission, choice)?;
            // The network is given as it starts, so it must start again.
            if self.permission == INTERNET {
                system::stop(&app.id)?;
            }
        }
        Ok(Outcome::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_choice_is_marked() {
        let page = Askers {
            permission: STORAGE_INFO.into(),
            apps: vec![AppPermissions {
                uid: 10_100,
                id: "a.a".into(),
                name: "A".into(),
                icon: String::new(),
                permissions: vec![(STORAGE_INFO.into(), State::Denied)],
            }],
        };
        let row = page.sections().remove(0).rows.remove(0);
        let (_, command) = &row.choices[row.chosen];
        assert_eq!(picked_permission(command), Some(("a.a", Choice::Deny)));
    }
}
