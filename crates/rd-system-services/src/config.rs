//! The configuration service's: keys and values, and their file form.

use crate::{MAX_ENTRIES, MAX_FILE, MAX_VALUE, valid_name};
use rd_interfaces::config::ICONS;
use rd_ipc_core::CallError;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Config {
    values: BTreeMap<String, String>,
}

impl Config {
    /// Parses `key = value` lines; `#` starts a comment line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut config = Self::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            line.split_once('=')
                .and_then(|(k, v)| config.set(k.trim(), v.trim()).ok())
                .ok_or_else(|| format!("line {}: invalid entry", number + 1))?;
        }
        Ok(config)
    }

    /// Adds the entries of `other`, replacing those already present.
    pub fn merge(&mut self, other: &Self) {
        self.values.extend(other.values.clone());
    }

    /// The entries in the form [`Config::parse`] reads.
    pub fn serialize(&self) -> String {
        self.values
            .iter()
            .map(|(key, value)| format!("{key} = {value}\n"))
            .collect()
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), CallError> {
        // Anything that would not survive being written to a file and parsed again.
        let unstable = value != value.trim() || value.chars().any(char::is_control);
        let full = self.values.len() >= MAX_ENTRIES && !self.values.contains_key(key);
        // One setting carries a whole file.
        let most = if key == ICONS { MAX_FILE } else { MAX_VALUE };
        if !valid_name(key) || value.len() > most || unstable || full {
            return Err(CallError::InvalidArguments);
        }
        self.values.insert(key.into(), value.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_and_rejects_unstorable_values() {
        let mut config = Config::default();
        assert!(config.set("a", "x\ny = 1").is_err());
        assert!(config.set("a", " x").is_err());
        config.set("a", "b = c").unwrap();
        let read = Config::parse(&config.serialize()).unwrap();
        assert_eq!(read.get("a"), Some("b = c".into()));
    }

    #[test]
    fn config_parses_and_validates() {
        let config = Config::parse("# c\n\nos.name = RustDroid\n").unwrap();
        assert_eq!(config.get("os.name"), Some("RustDroid".into()));
        assert!(Config::parse("no-equals").is_err());
        assert!(Config::parse("Bad Key = 1").is_err());
    }
}
