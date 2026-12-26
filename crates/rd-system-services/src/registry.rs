//! The service manager's: who may claim a name, and which names are live.

use crate::{MAX_ENTRIES, valid_name};
use rd_interfaces::ids;
use rd_interfaces::manager::Registration;
use rd_ipc_core::CallError;
use std::collections::BTreeMap;

/// A service name may only be claimed by its owner, with the socket named after it.
pub fn may_register(entry: &Registration, caller_uid: u32, own_uid: u32) -> Result<(), CallError> {
    let owner =
        caller_uid == 0 || caller_uid == own_uid || ids::owner(&entry.name) == Some(caller_uid);
    if owner && entry.socket == format!("{}.sock", entry.name) {
        Ok(())
    } else {
        Err(CallError::PermissionDenied)
    }
}

#[derive(Default)]
pub struct Registry {
    services: BTreeMap<String, String>,
}

impl Registry {
    /// Records a service. A live name cannot be taken over by another socket.
    pub fn register(
        &mut self,
        entry: Registration,
        alive: impl Fn(&str) -> bool,
    ) -> Result<(), CallError> {
        if !valid_name(&entry.name) || !valid_name(&entry.socket) {
            return Err(CallError::InvalidArguments);
        }
        match self.services.get(&entry.name) {
            Some(socket) if *socket != entry.socket && alive(socket) => {
                return Err(CallError::Failed("name is in use".into()));
            }
            None if self.services.len() >= MAX_ENTRIES => {
                return Err(CallError::Failed("registry is full".into()));
            }
            _ => {}
        }
        self.services.insert(entry.name, entry.socket);
        Ok(())
    }

    /// Returns the socket of a service, forgetting it if it has died.
    pub fn lookup(&mut self, name: &str, alive: impl Fn(&str) -> bool) -> Option<String> {
        let socket = self.services.get(name)?;
        if alive(socket) {
            return Some(socket.clone());
        }
        self.services.remove(name);
        None
    }

    pub fn list(&mut self, alive: impl Fn(&str) -> bool) -> Vec<String> {
        self.services.retain(|_, socket| alive(socket));
        self.services.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, socket: &str) -> Registration {
        Registration {
            name: name.into(),
            socket: socket.into(),
        }
    }

    #[test]
    fn live_names_are_protected_and_dead_ones_removed() {
        let mut registry = Registry::default();
        registry.register(entry("a", "one"), |_| true).unwrap();
        registry.register(entry("a", "one"), |_| true).unwrap();
        assert!(registry.register(entry("a", "two"), |_| true).is_err());
        registry.register(entry("a", "two"), |_| false).unwrap();
        assert_eq!(registry.lookup("a", |_| true), Some("two".into()));
        assert_eq!(registry.lookup("a", |_| false), None);
        assert_eq!(registry.list(|_| true), Vec::<String>::new());
    }

    #[test]
    fn names_belong_to_their_owner() {
        let log = entry("rustdroid.log", "rustdroid.log.sock");
        assert!(may_register(&log, ids::LOG, ids::MANAGER).is_ok());
        assert!(may_register(&log, ids::HELLO, ids::MANAGER).is_err());
        assert!(may_register(&entry("rustdroid.log", "x"), ids::LOG, ids::MANAGER).is_err());
    }
}
