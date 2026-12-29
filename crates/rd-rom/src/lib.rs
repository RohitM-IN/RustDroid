//! A `.rdrom` file: a signed manifest followed by the kernel, the initramfs and, unless left
//! out, the web browser's disk (see README.md).
//!
//! Nothing in a file is believed before the signature on its manifest has been checked.

use ed25519_dalek::{Signature, Signer, VerifyingKey};
use rd_package::SigningKey;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt;

/// A whole file of more is not read.
pub const MAX_ROM: usize = 512 * 1024 * 1024;
const MAX_MANIFEST: usize = 4 * 1024;
const MAGIC: &[u8; 8] = b"RDROM001";
/// Keeps a ROM signature from passing as a signature of anything else.
const CONTEXT: &[u8] = b"rustdroid rom 1\0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    NotARom,
    BadSignature,
    Manifest(String),
    /// An image does not have the size or contents the manifest says.
    Damaged(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "larger than {} MiB", MAX_ROM >> 20),
            Self::NotARom => f.write_str("not a ROM"),
            Self::BadSignature => f.write_str("the signature does not match the manifest"),
            Self::Manifest(why) => write!(f, "manifest: {why}"),
            Self::Damaged(what) => write!(f, "{what} is damaged"),
        }
    }
}

impl std::error::Error for Error {}

/// What the system is, apart from its images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub version: String,
    pub architecture: String,
    /// The machine it is built for.
    pub profile: String,
    pub cmdline: String,
}

/// A ROM whose signature and images have been checked.
#[derive(Debug)]
pub struct Rom<'a> {
    pub about: About,
    /// The public key it is signed with.
    pub developer: [u8; 32],
    pub kernel: &'a [u8],
    pub initramfs: &'a [u8],
    /// The web browser's disk, if the system has it.
    pub browser: Option<&'a [u8]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    version: String,
    architecture: String,
    profile: String,
    cmdline: String,
    kernel: Image,
    initramfs: Image,
    browser: Option<Image>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    size: usize,
    sha256: String,
}

/// Short and plain enough to be written between quotes, shown, and given to a kernel.
fn plain(text: &str, longest: usize) -> bool {
    !text.is_empty()
        && text.len() <= longest
        && text
            .bytes()
            .all(|b| (b' '..=b'~').contains(&b) && b != b'"' && b != b'\\')
}

impl About {
    fn check(&self) -> Result<(), Error> {
        for (name, value, longest) in [
            ("version", &self.version, 32),
            ("architecture", &self.architecture, 32),
            ("profile", &self.profile, 64),
            ("cmdline", &self.cmdline, 1024),
        ] {
            if !plain(value, longest) {
                return Err(Error::Manifest(format!("bad {name}")));
            }
        }
        Ok(())
    }
}

fn digest(bytes: &[u8]) -> String {
    rd_package::hex(&Sha256::digest(bytes))
}

pub fn build(
    about: &About,
    kernel: &[u8],
    initramfs: &[u8],
    browser: Option<&[u8]>,
    key: &SigningKey,
) -> Result<Vec<u8>, Error> {
    about.check()?;
    let image = |name: &str, bytes: &[u8]| {
        format!(
            "[{name}]\nsize = {}\nsha256 = \"{}\"\n",
            bytes.len(),
            digest(bytes)
        )
    };
    let manifest = format!(
        "format = 1\nversion = \"{}\"\narchitecture = \"{}\"\nprofile = \"{}\"\ncmdline = \"{}\"\n{}{}{}",
        about.version,
        about.architecture,
        about.profile,
        about.cmdline,
        image("kernel", kernel),
        image("initramfs", initramfs),
        browser.map_or_else(String::new, |bytes| image("browser", bytes)),
    );
    let signature = key.sign(&[CONTEXT, manifest.as_bytes()].concat());
    let rom = [
        &MAGIC[..],
        &(manifest.len() as u32).to_le_bytes(),
        manifest.as_bytes(),
        key.verifying_key().as_bytes(),
        &signature.to_bytes(),
        kernel,
        initramfs,
        browser.unwrap_or_default(),
    ]
    .concat();
    verify(&rom)?;
    Ok(rom)
}

pub fn verify(rom: &[u8]) -> Result<Rom<'_>, Error> {
    if rom.len() > MAX_ROM {
        return Err(Error::TooLarge);
    }
    let rest = rom.strip_prefix(MAGIC).ok_or(Error::NotARom)?;
    let (length, rest) = rest.split_first_chunk::<4>().ok_or(Error::NotARom)?;
    let length = u32::from_le_bytes(*length) as usize;
    if length > MAX_MANIFEST {
        return Err(Error::NotARom);
    }
    let (manifest, rest) = rest.split_at_checked(length).ok_or(Error::NotARom)?;
    let (developer, rest) = rest.split_first_chunk::<32>().ok_or(Error::NotARom)?;
    let (signature, rest) = rest.split_first_chunk::<64>().ok_or(Error::NotARom)?;
    VerifyingKey::from_bytes(developer)
        .and_then(|key| {
            let signed = [CONTEXT, manifest].concat();
            key.verify_strict(&signed, &Signature::from_bytes(signature))
        })
        .map_err(|_| Error::BadSignature)?;

    let text = std::str::from_utf8(manifest).map_err(|e| Error::Manifest(e.to_string()))?;
    let manifest: Manifest = toml::from_str(text).map_err(|e| Error::Manifest(e.to_string()))?;
    if manifest.format != 1 {
        return Err(Error::Manifest(format!("format {}", manifest.format)));
    }
    let about = About {
        version: manifest.version,
        architecture: manifest.architecture,
        profile: manifest.profile,
        cmdline: manifest.cmdline,
    };
    about.check()?;

    let (kernel, rest) = rest
        .split_at_checked(manifest.kernel.size)
        .ok_or(Error::Damaged("kernel"))?;
    if digest(kernel) != manifest.kernel.sha256 {
        return Err(Error::Damaged("kernel"));
    }
    let (initramfs, rest) = rest
        .split_at_checked(manifest.initramfs.size)
        .ok_or(Error::Damaged("initramfs"))?;
    if digest(initramfs) != manifest.initramfs.sha256 {
        return Err(Error::Damaged("initramfs"));
    }
    // Nothing may follow the last image.
    let browser = match manifest.browser {
        Some(image) if rest.len() == image.size && digest(rest) == image.sha256 => Some(rest),
        Some(_) => return Err(Error::Damaged("browser")),
        None if rest.is_empty() => None,
        None => return Err(Error::Damaged("initramfs")),
    };
    Ok(Rom {
        about,
        developer: *developer,
        kernel,
        initramfs,
        browser,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about() -> About {
        About {
            version: "1.0".into(),
            architecture: "x86_64".into(),
            profile: "qemu-x86_64".into(),
            cmdline: "console=ttyS0 panic=1".into(),
        }
    }

    fn rom() -> Vec<u8> {
        let key = SigningKey::from_bytes(&[7; 32]);
        build(&about(), b"kernel", b"initramfs", Some(b"browser"), &key).unwrap()
    }

    #[test]
    fn a_rom_is_read_back() {
        let file = rom();
        let read = verify(&file).unwrap();
        assert_eq!(read.about, about());
        assert_eq!(
            (read.kernel, read.initramfs),
            (&b"kernel"[..], &b"initramfs"[..])
        );
        assert_eq!(read.browser, Some(&b"browser"[..]));
    }

    #[test]
    fn the_browser_may_be_left_out() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let file = build(&about(), b"kernel", b"initramfs", None, &key).unwrap();
        assert_eq!(verify(&file).unwrap().browser, None);
        assert!(verify(&[&file[..], b"x"].concat()).is_err());
    }

    #[test]

    fn any_change_is_refused() {
        let file = rom();
        for at in 0..file.len() {
            let mut changed = file.clone();
            changed[at] ^= 1;
            assert!(verify(&changed).is_err(), "byte {at}");
            assert!(verify(&file[..at]).is_err(), "cut at {at}");
        }
        assert!(verify(&[&file[..], b"x"].concat()).is_err());
    }

    #[test]
    fn text_that_could_change_the_manifest_is_refused() {
        let mut bad = about();
        bad.version = "1\"\nprofile = \"other".into();
        let key = SigningKey::from_bytes(&[7; 32]);
        assert!(build(&bad, b"k", b"i", None, &key).is_err());
    }
}
