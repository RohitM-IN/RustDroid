//! Asking the user to allow something.

use super::Device;
use crate::{Access, Permission};
use rd_interfaces::permissions::{self, NETWORK_STATE, Request, STORAGE_INFO, State, Status};
use rd_service::{Error, connect};

impl Device {
    fn state(permission: Permission, ask: bool) -> Result<State, Error> {
        let name = match permission {
            Permission::NetworkState => NETWORK_STATE,
            Permission::StorageInfo => STORAGE_INFO,
        }
        .to_owned();
        let mut service = connect(permissions::NAME)?;
        Ok(if ask {
            service.invoke::<Request>(&name)?
        } else {
            service.invoke::<Status>(&name)?
        })
    }

    fn read(permission: Permission, ask: bool) -> Access {
        match Self::state(permission, ask) {
            Ok(State::Granted | State::Once) => Access::Granted,
            Ok(State::Asking) => Access::Asking,
            Ok(State::Undecided) => Access::NotAsked,
            Ok(State::Denied) | Err(_) => Access::Refused,
        }
    }

    /// Where a permission stands, without asking anyone.
    pub fn access(&mut self, permission: Permission) -> Access {
        Self::read(permission, false)
    }

    /// Asks the user, if need be. Call when they do something that needs the permission, and
    /// while the result is `Asking`, look with [`Device::access`].
    pub fn ask(&mut self, permission: Permission) -> Access {
        Self::read(permission, true)
    }
}
