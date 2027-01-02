//! What an application says about itself.

use crate::Error;
use serde::Deserialize;

const MAX_ID: usize = 64;
const MAX_NAME: usize = 30;
pub(crate) const MAX_MANIFEST: usize = 4 * 1024;

/// Something an application may be allowed to do once the user agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    NetworkState,
    StorageInfo,
}

impl Permission {
    /// As written in a manifest.
    pub fn name(self) -> &'static str {
        match self {
            Self::NetworkState => "network-state",
            Self::StorageInfo => "storage-info",
        }
    }
}

/// What a package is, if not a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Looks,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// `looks` for a package of themes and icon packs, which has no program.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// Who the application is, such as `com.example.notes`. It becomes a directory name.
    pub id: String,
    /// What the launcher shows.
    pub name: String,
    /// An update must carry a higher one.
    pub version: u32,
    /// What its icon shows, such as `music` or `mail`: the applied icon pack draws it. A name
    /// the pack does not have is shown as the initial.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Whether it may read and write the folder applications share.
    #[serde(default)]
    pub shared_files: bool,
    /// Whether it may use the network. As on Android, it is given at install, without asking.
    #[serde(default)]
    pub internet: bool,
    /// Whether others may hand it text, as by "Share".
    #[serde(default)]
    pub takes_text: bool,
    /// Whether it can be opened on a file, as by "Open with".
    #[serde(default)]
    pub takes_files: bool,
    /// The endings of the files it opens, such as `txt`; any file if there are none.
    #[serde(default)]
    pub file_types: Vec<String>,
}

/// Two or more parts joined by dots, each a lowercase letter and then letters, digits or `_`.
pub fn valid_id(id: &str) -> bool {
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_lowercase())
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    id.len() <= MAX_ID && id.contains('.') && id.split('.').all(part)
}

/// Text that is safe to show: nothing invisible, which could make one name look like another.
fn valid_name(name: &str) -> bool {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= MAX_NAME
        && !name.chars().any(hidden)
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let bad = |why: &str| Error::Manifest(why.into());
        if bytes.len() > MAX_MANIFEST {
            return Err(bad("too large"));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| bad("not UTF-8"))?;
        let manifest: Self = toml::from_str(text).map_err(|e| Error::Manifest(e.to_string()))?;
        if !valid_id(&manifest.id) {
            return Err(bad("invalid id"));
        }
        if !valid_name(&manifest.name) {
            return Err(bad("invalid name"));
        }
        if !manifest.icon.is_empty() && !rd_ui::icons::is_icon_name(&manifest.icon) {
            return Err(bad("invalid icon"));
        }
        if manifest.version == 0 {
            return Err(bad("version starts at 1"));
        }
        let mut seen = manifest.permissions.iter().enumerate();
        if seen.any(|(i, p)| manifest.permissions[..i].contains(p)) {
            return Err(bad("permission listed twice"));
        }
        let asks = !manifest.permissions.is_empty()
            || manifest.shared_files
            || manifest.internet
            || manifest.takes_text
            || manifest.takes_files;
        let ending = |e: &String| {
            (1..=16).contains(&e.len())
                && e.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        };
        let types = &manifest.file_types;
        if types.len() > 32 || !types.iter().all(ending) {
            return Err(bad("invalid file type"));
        }
        if !types.is_empty() && !manifest.takes_files {
            return Err(bad("file_types needs takes_files"));
        }
        if manifest.looks_only() && asks {
            return Err(bad("a package of looks asks for nothing"));
        }
        Ok(manifest)
    }

    /// Whether it is themes and icons only, with no program to run.
    pub fn looks_only(&self) -> bool {
        self.kind == Some(Kind::Looks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(id: &str, name: &str, rest: &str) -> Result<Manifest, Error> {
        Manifest::parse(format!("id = '{id}'\nname = \"{name}\"\n{rest}").as_bytes())
    }

    #[test]
    fn a_complete_manifest_is_read() {
        let manifest = parse(
            "com.example.notes",
            "Notes",
            "version = 2\npermissions = ['storage-info']",
        )
        .unwrap();
        assert_eq!(manifest.version, 2);
        assert_eq!(manifest.permissions, [Permission::StorageInfo]);
    }

    #[test]
    fn ids_and_names_that_could_mislead_are_refused() {
        for id in ["", "notes", "../etc", "a..b", "a.b/c", "A.b", "a.1", ".a.b"] {
            assert!(parse(id, "N", "version = 1").is_err(), "{id}");
        }
        for name in ["", " x", "a\\nb", "Sett\\u200bings", "\\u202eabc"] {
            assert!(parse("a.b", name, "version = 1").is_err(), "{name}");
        }
        for rest in [
            "version = 0",
            "version = 1\nicon = '../x'",
            "version = 1\nextra = 1",
            "version = 1\npermissions = ['input']",
            "version = 1\npermissions = ['network-state', 'network-state']",
        ] {
            assert!(parse("a.b", "N", rest).is_err(), "{rest}");
        }
    }
}
