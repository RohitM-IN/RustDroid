//! Service definitions, one TOML file each, and their start order.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSpec {
    pub name: String,
    pub exec: String,
    /// The user it runs as. Required, so that running as root is always written down.
    pub uid: u32,
    /// Starts it as root, told to become `uid`, so that it can keep the right to configure
    /// the network. Only for a program that does that before anything else.
    #[serde(default)]
    pub network_admin: bool,
    /// The same, for the right to set the clock.
    #[serde(default)]
    pub clock_admin: bool,
    /// Device nodes, or directories of them, handed to the service before it starts.
    #[serde(default)]
    pub devices: Vec<String>,
    /// Whether to give it a private directory, `/data/<name>`.
    #[serde(default)]
    pub data: bool,
    /// Makes `/data/<this>`, which the service owns and everyone may read.
    #[serde(default)]
    pub shared_data: Option<String>,
    /// Makes `/data/<this>` likewise, for data only: nothing in it can be run.
    pub published: Option<String>,
    /// Whether to let it into the shared folder and the SD card, which only their group may
    /// enter.
    #[serde(default)]
    pub shared_files: bool,
    /// The profile `rd-sandbox` shuts it in with, if it is to be shut in.
    #[serde(default)]
    pub sandbox: Option<String>,
    /// Another user for the named boot test.
    #[serde(default)]
    pub test_uid: BTreeMap<String, u32>,
    #[serde(default)]
    pub args: Vec<String>,
    /// Services to start before this one. Starting does not mean ready: clients retry.
    #[serde(default)]
    pub after: Vec<String>,
    /// Extra arguments used only when init runs the named boot test.
    #[serde(default)]
    pub test_args: BTreeMap<String, Vec<String>>,
}

/// Reads `*.toml` files. Bad files are reported and skipped, so one cannot stop the boot.
pub fn load(directory: &Path) -> io::Result<(Vec<ServiceSpec>, Vec<String>)> {
    let mut paths: Vec<_> = fs::read_dir(directory)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<io::Result<_>>()?;
    paths.sort();

    let (mut specs, mut errors) = (Vec::new(), Vec::new());
    for path in paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
    {
        let parsed = fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| toml::from_str(&text).map_err(|e| e.to_string()));
        match parsed {
            Ok(spec) => specs.push(spec),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    Ok((specs, errors))
}

/// Orders services after their dependencies. Services that cannot be ordered, because of a
/// cycle or a missing or duplicated name, are reported and left out.
pub fn start_order(mut pending: Vec<ServiceSpec>) -> (Vec<ServiceSpec>, Vec<String>) {
    let mut ordered: Vec<ServiceSpec> = Vec::new();
    let mut errors = Vec::new();
    let done = |ordered: &[ServiceSpec], name: &str| ordered.iter().any(|s| s.name == name);
    while let Some(index) = pending
        .iter()
        .position(|s| s.after.iter().all(|name| done(&ordered, name)))
    {
        let spec = pending.remove(index);
        if done(&ordered, &spec.name) {
            errors.push(format!("{}: defined twice", spec.name));
        } else {
            ordered.push(spec);
        }
    }
    errors.extend(
        pending
            .iter()
            .map(|s| format!("{}: unmet dependencies {:?}", s.name, s.after)),
    );
    (ordered, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_interfaces::ids;

    fn spec(name: &str, after: &[&str]) -> ServiceSpec {
        toml::from_str(&format!(
            "name = '{name}'\nexec = '/x'\nuid = 1\nafter = {after:?}"
        ))
        .unwrap()
    }

    #[test]
    fn dependencies_start_first_and_impossible_ones_are_dropped() {
        let (ordered, errors) = start_order(vec![
            spec("app", &["base"]),
            spec("base", &[]),
            spec("loop-a", &["loop-b"]),
            spec("loop-b", &["loop-a"]),
            spec("orphan", &["absent"]),
        ]);
        let names: Vec<_> = ordered.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["base", "app"]);
        assert_eq!(errors.len(), 3);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(toml::from_str::<ServiceSpec>("name='a'\nexec='b'\nuid=1\nrestrat=1").is_err());
    }

    #[test]
    fn shipped_service_files_are_valid() {
        let directory = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../board/qemu-x86_64/rootfs-overlay/etc/rustdroid/services"
        );
        let (specs, errors) = load(Path::new(directory)).unwrap();
        let count = specs.len();
        let (ordered, order_errors) = start_order(specs);
        assert_eq!((errors, order_errors), (vec![], vec![]));
        assert_eq!(ordered.len(), count);
        assert_eq!(ordered[0].name, "rd-servicemanager");

        // Each service has its own user, and none is root outside a test.
        let mut uids: Vec<_> = ordered.iter().map(|s| s.uid).collect();
        uids.sort();
        uids.dedup();
        assert_eq!(uids.len(), count);
        assert!(uids.iter().all(|&uid| uid != 0));
        assert!(
            uids.iter()
                .all(|&uid| ids::is_system(uid) || uid == ids::BROWSER || uid >= ids::FIRST_APP)
        );
    }
}
