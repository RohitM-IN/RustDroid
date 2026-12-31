//! The application package: a tar archive followed by its developer's signature.
//!
//! ```text
//! tar:  manifest.toml, app, assets/...
//! 8     magic "RDPKG001"
//! 32    the developer's Ed25519 public key
//! 64    signature of everything before the magic
//! ```
//!
//! Developers sign with their own keys, so a good signature says who built a package, not that
//! it is safe. Everything inside is checked as hostile input.

mod keys;
mod manifest;

pub use ed25519_dalek::SigningKey;
use ed25519_dalek::{Signature, Signer, VerifyingKey};
pub use keys::{hex, keygen, parse_key};
pub use manifest::{Kind, Manifest, Permission, valid_id};
use rd_ui::look;
use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;

pub const MAX_PACKAGE: usize = 32 * 1024 * 1024;
const MAX_FILES: usize = 256;
const MAX_PATH: usize = 100;
const MAGIC: &[u8; 8] = b"RDPKG001";
const TRAILER: usize = MAGIC.len() + 32 + 64;
/// Keeps a package signature from passing as a signature of anything else.
const CONTEXT: &[u8] = b"rustdroid package 1\0";

pub const MANIFEST: &str = "manifest.toml";
pub const PROGRAM: &str = "app";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    NotAPackage,
    BadSignature,
    Manifest(String),
    Archive(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "larger than {} MiB", MAX_PACKAGE >> 20),
            Self::NotAPackage => f.write_str("not a package"),
            Self::BadSignature => f.write_str("the signature does not match the contents"),
            Self::Manifest(why) => write!(f, "manifest: {why}"),
            Self::Archive(why) => write!(f, "archive: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// A package whose signature and contents have been checked.
#[derive(Debug)]
pub struct Package<'a> {
    pub manifest: Manifest,
    /// The manifest as written.
    pub manifest_bytes: &'a [u8],
    /// Who signed it. An update must be signed by the same key.
    pub developer: [u8; 32],
    /// Every file but the manifest, by path. Paths are safe to join to a directory.
    pub files: BTreeMap<String, &'a [u8]>,
}

/// Whether a path is the program or a plain file below `assets/`.
fn allowed(path: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && !p.starts_with('.')
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    path == PROGRAM
        || path == MANIFEST
        || (path.len() <= MAX_PATH
            && path
                .strip_prefix("assets/")
                .is_some_and(|rest| rest.split('/').all(part)))
}

/// The files of an archive, read without copying. Only ordinary files are accepted: no links,
/// devices, directories or long name extensions.
fn entries(archive: &[u8]) -> Result<BTreeMap<String, &[u8]>, Error> {
    let broken = |e: std::io::Error| Error::Archive(e.to_string());
    let bad = |why: &str, path: &str| Error::Archive(format!("{why}: {path:?}"));
    let mut reader = tar::Archive::new(archive);
    let mut files = BTreeMap::new();
    for entry in reader.entries().map_err(broken)?.raw(true) {
        let mut entry = entry.map_err(broken)?;
        let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        if entry.header().entry_type() != tar::EntryType::Regular {
            return Err(bad("not an ordinary file", &path));
        }
        if !allowed(&path) {
            return Err(bad("path not allowed", &path));
        }
        let start = usize::try_from(entry.raw_file_position()).map_err(|_| Error::TooLarge)?;
        let size = usize::try_from(entry.size()).map_err(|_| Error::TooLarge)?;
        let contents = start
            .checked_add(size)
            .and_then(|end| archive.get(start..end))
            .ok_or_else(|| bad("cut short", &path))?;
        // Reading moves the reader past the entry.
        std::io::copy(&mut (&mut entry).take(size as u64), &mut std::io::sink()).map_err(broken)?;
        if files.len() == MAX_FILES {
            return Err(Error::Archive("too many files".into()));
        }
        if files.insert(path.clone(), contents).is_some() {
            return Err(bad("listed twice", &path));
        }
    }
    // A file cannot also be the directory of another.
    for path in files.keys() {
        let mut parents = path.match_indices('/').map(|(at, _)| &path[..at]);
        if parents.any(|parent| files.contains_key(parent)) {
            return Err(bad("inside a file", path));
        }
    }
    Ok(files)
}

/// The manifest, parsed and as written, and the other files.
type Contents<'a> = (Manifest, &'a [u8], BTreeMap<String, &'a [u8]>);

fn contents(archive: &[u8]) -> Result<Contents<'_>, Error> {
    let mut files = entries(archive)?;
    let manifest = files
        .remove(MANIFEST)
        .ok_or_else(|| Error::Archive("no manifest.toml".into()))?;
    let described = Manifest::parse(manifest)?;
    if described.looks_only() {
        looks_only(&files)?;
    } else {
        let program = files
            .get(PROGRAM)
            .ok_or_else(|| Error::Archive("no program called app".into()))?;
        if !program.starts_with(b"\x7fELF") {
            return Err(Error::Archive("app is not an executable".into()));
        }
    }
    // Whatever kind of package, the looks it carries are fit to be used.
    for (path, contents) in &files {
        check_look(path, contents)?;
        check_icon(path, contents)?;
    }
    Ok((described, manifest, files))
}

/// A package of looks has no program, and something to look at.
fn looks_only(files: &BTreeMap<String, &[u8]>) -> Result<(), Error> {
    if files.contains_key(PROGRAM) {
        return Err(Error::Archive("a package of looks has no program".into()));
    }
    if !files.keys().any(|path| look_id(path).is_some()) {
        return Err(Error::Archive("no .rdtheme file in assets".into()));
    }
    Ok(())
}

/// The id of a look, if `path` is one that would be found: a `.rdtheme` file right in assets.
fn look_id(path: &str) -> Option<&str> {
    let name = path.strip_prefix("assets/")?;
    let id = name.strip_suffix(look::ENDING)?.strip_suffix('.')?;
    (!id.contains('/')).then_some(id)
}

fn check_look(path: &str, contents: &[u8]) -> Result<(), Error> {
    let Some(id) = look_id(path) else {
        return Ok(());
    };
    let bad = |why: String| Error::Archive(format!("{path}: {why}"));
    let text = std::str::from_utf8(contents).map_err(|_| bad("not text".into()))?;
    look::parse(id, text).map_err(bad)?;
    Ok(())
}

/// The application's own icon, if `path` is it.
fn check_icon(path: &str, contents: &[u8]) -> Result<(), Error> {
    if path.strip_prefix("assets/") != Some(rd_ui::icons::APP_ICON) {
        return Ok(());
    }
    let bad = |why: String| Error::Archive(format!("{path}: {why}"));
    let text = std::str::from_utf8(contents).map_err(|_| bad("not text".into()))?;
    rd_ui::icons::check_app_icon(text).map_err(bad)
}

/// Checks the signature and then the contents.
pub fn verify(package: &[u8]) -> Result<Package<'_>, Error> {
    if package.len() > MAX_PACKAGE {
        return Err(Error::TooLarge);
    }
    let at = package
        .len()
        .checked_sub(TRAILER)
        .ok_or(Error::NotAPackage)?;
    let (archive, trailer) = package.split_at(at);
    let rest = trailer.strip_prefix(MAGIC).ok_or(Error::NotAPackage)?;
    let (developer, signature) = rest.split_first_chunk::<32>().ok_or(Error::NotAPackage)?;
    let signature = Signature::from_slice(signature).map_err(|_| Error::BadSignature)?;
    VerifyingKey::from_bytes(developer)
        .and_then(|key| key.verify_strict(&signed(archive), &signature))
        .map_err(|_| Error::BadSignature)?;
    let (manifest, manifest_bytes, files) = contents(archive)?;
    Ok(Package {
        manifest,
        manifest_bytes,
        developer: *developer,
        files,
    })
}

fn signed(archive: &[u8]) -> Vec<u8> {
    [CONTEXT, archive].concat()
}

/// Appends the signature to an archive.
fn sign(mut archive: Vec<u8>, key: &SigningKey) -> Vec<u8> {
    let signature = key.sign(&signed(&archive));
    archive.extend_from_slice(MAGIC);
    archive.extend_from_slice(key.verifying_key().as_bytes());
    archive.extend_from_slice(&signature.to_bytes());
    archive
}

/// Packs and signs an application. `files` are everything but the manifest, by path.
/// The result has passed [`verify`].
pub fn build(
    manifest: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
    key: &SigningKey,
) -> Result<Vec<u8>, Error> {
    let broken = |e: std::io::Error| Error::Archive(e.to_string());
    let mut archive = tar::Builder::new(Vec::new());
    let all = std::iter::once((MANIFEST, manifest))
        .chain(files.iter().map(|(p, c)| (p.as_str(), c.as_slice())));
    for (path, contents) in all {
        if !allowed(path) {
            return Err(Error::Archive(format!("path not allowed: {path:?}")));
        }
        // The same input gives the same package: no times or owners.
        let mut header = tar::Header::new_ustar();
        header.set_size(contents.len() as u64);
        header.set_mode(if path == PROGRAM { 0o755 } else { 0o644 });
        header.set_entry_type(tar::EntryType::Regular);
        archive
            .append_data(&mut header, path, contents)
            .map_err(broken)?;
    }
    let package = sign(archive.into_inner().map_err(broken)?, key);
    verify(&package)?;
    Ok(package)
}

#[cfg(test)]
mod tests;
