//! A view of the files holding only what is put into it, and moving into it.

use nix::mount::{MsFlags, mount};
use nix::unistd::{chdir, chroot};
use std::error::Error;
use std::fs::{self, File};
use std::path::Path;

/// Where the new view is put together. Mounted over, so nothing is written to it.
pub const ROOT: &str = "/run/rd-sandbox";

/// Starts an empty view. The caller has already taken a mount namespace of its own.
pub fn start() -> Result<(), Box<dyn Error>> {
    let none = None::<&str>;
    // So that nothing done here is seen outside.
    mount(none, "/", none, MsFlags::MS_REC | MsFlags::MS_PRIVATE, none)?;
    fs::create_dir_all(ROOT)?;
    let flags = MsFlags::MS_NOSUID | MsFlags::MS_NODEV;
    mount(
        Some("tmpfs"),
        ROOT,
        Some("tmpfs"),
        flags,
        Some("size=64k,mode=755"),
    )?;
    Ok(())
}

fn bind(source: &str, target: &str, flags: MsFlags) -> Result<(), Box<dyn Error>> {
    let target = format!("{ROOT}{target}");
    if Path::new(source).is_dir() {
        fs::create_dir_all(&target)?;
    } else {
        if let Some(parent) = Path::new(&target).parent() {
            fs::create_dir_all(parent)?;
        }
        File::create(&target)?;
    }
    let none = None::<&str>;
    mount(Some(source), target.as_str(), none, MsFlags::MS_BIND, none)?;
    let flags = MsFlags::MS_REMOUNT | MsFlags::MS_BIND | MsFlags::MS_NOSUID | flags;
    mount(none, target.as_str(), none, flags, none)?;
    Ok(())
}

/// Shows `source` at `target` inside the new view, read only.
pub fn show(source: &str, target: &str) -> Result<(), Box<dyn Error>> {
    // A device node is of no use where devices are refused.
    let devices = if source.starts_with("/dev/") {
        MsFlags::empty()
    } else {
        MsFlags::MS_NODEV
    };
    bind(source, target, MsFlags::MS_RDONLY | devices)
}

/// Shows `source` at `target`, to be written to but never run from.
pub fn lend(source: &str, target: &str) -> Result<(), Box<dyn Error>> {
    bind(source, target, MsFlags::MS_NOEXEC | MsFlags::MS_NODEV)
}

/// A name in the view standing for `to`, as seen from within it.
pub fn link(to: &str, name: &str) -> Result<(), Box<dyn Error>> {
    let at = format!("{ROOT}{name}");
    if let Some(parent) = Path::new(&at).parent() {
        fs::create_dir_all(parent)?;
    }
    std::os::unix::fs::symlink(to, at)?;
    Ok(())
}

/// Makes the view the root. Nothing outside it can be reached after this.
pub fn enter() -> Result<(), Box<dyn Error>> {
    let none = None::<&str>;
    // The view itself cannot be written to either.
    let read_only =
        MsFlags::MS_REMOUNT | MsFlags::MS_RDONLY | MsFlags::MS_NOSUID | MsFlags::MS_NODEV;
    mount(none, ROOT, none, read_only, none)?;

    // An initramfs root cannot be pivoted away from; moving the view over it does as well.
    chdir(ROOT)?;
    mount(Some("."), "/", none, MsFlags::MS_MOVE, none)?;
    chroot(".")?;
    chdir("/")?;
    Ok(())
}
