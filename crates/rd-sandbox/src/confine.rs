//! Shutting an application in, and then becoming it.

use crate::filter;
use crate::limits::{self, Limits};
use crate::view::{self, lend, link, show};
use nix::sched::{CloneFlags, unshare};
use nix::sys::prctl::set_no_new_privs;
use nix::sys::resource::{Resource, setrlimit};
use nix::unistd::{Gid, Uid, chown, setgid, setgroups, setuid};
use rd_interfaces::ids;
use rd_interfaces::permissions::{self, INTERNET};
use rd_package::Manifest;
use std::error::Error;
use std::fs::{self, File, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Where each application keeps what it saves, in a directory named after it.
const APP_DATA: &str = "/data/appdata";

/// Removes what uninstalled applications left, and returns this one's directory. One left
/// by an earlier installation belongs to another user, and is started afresh.
fn own_data(id: &str, uid: u32) -> Result<String, Box<dyn Error>> {
    fs::create_dir_all(APP_DATA)?;
    fs::set_permissions(APP_DATA, Permissions::from_mode(0o755))?;
    for entry in fs::read_dir(APP_DATA)? {
        let entry = entry?;
        if !Path::new("/data/apps").join(entry.file_name()).exists() {
            // Another application may be starting, and doing the same.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    let own = format!("{APP_DATA}/{id}");
    if fs::symlink_metadata(&own).is_ok_and(|found| found.uid() != uid) {
        fs::remove_dir_all(&own)?;
    }
    fs::create_dir_all(&own)?;
    fs::set_permissions(&own, Permissions::from_mode(0o700))?;
    chown(
        Path::new(&own),
        Some(Uid::from_raw(uid)),
        Some(Gid::from_raw(uid)),
    )?;
    Ok(own)
}

/// The one application that may look at the system's files.
const FILES: &str = "com.rustdroid.files";

/// What every application may use. What Files copies into the shared folder counts as its own, so
/// it alone may keep any amount.
const MOST: Limits = Limits {
    memory: 384 << 20,
    tasks: 64,
    storage: Some(512 << 20),
};

/// What applications that ask for it read and write together.
const SHARED: &str = "/data/shared";

/// Makes the shared folder, which only its group may enter.
fn make_shared() -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(SHARED)?;
    chown(
        Path::new(SHARED),
        None,
        Some(Gid::from_raw(ids::SHARED_FILES)),
    )?;
    // New files belong to the group, whoever makes them.
    fs::set_permissions(SHARED, Permissions::from_mode(0o2770))?;
    Ok(())
}

/// The ID names one directory. Init checks it too; this is the last step before using it.
fn plain(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._".contains(&b))
}

/// Whether the user has left the application its network. Not, if that cannot be learnt.
fn allowed(uid: u32) -> bool {
    let asked = rd_service::connect(permissions::NAME).and_then(|mut service| {
        Ok(service.invoke::<permissions::Check>(&(uid, INTERNET.to_owned()))?)
    });
    asked.unwrap_or_else(|error| {
        eprintln!("[SANDBOX] no network for {uid}: cannot ask about it: {error}");
        false
    })
}

/// Returns whether the application may use the network.
fn confine(id: &str, uid: u32) -> Result<bool, Box<dyn Error>> {
    if !plain(id) || uid == 0 {
        return Err("refused".into());
    }
    // Before the view is built, as what sets them is not in it.
    let storage = MOST.storage.filter(|_| id != FILES);
    limits::apply(id, uid, Limits { storage, ..MOST })?;
    let manifest = Manifest::parse(&fs::read(format!("/data/apps/{id}/manifest.toml"))?)?;
    let mut apart = CloneFlags::CLONE_NEWNS | CloneFlags::CLONE_NEWIPC | CloneFlags::CLONE_NEWUTS;
    let internet = manifest.internet && allowed(uid);
    // With a network of its own, which has nothing in it, there is none to reach.
    if !internet {
        apart |= CloneFlags::CLONE_NEWNET;
    }
    unshare(apart)?;
    view::start()?;
    show("/dev/null", "/dev/null")?;
    show("/usr/share/rustdroid", "/usr/share/rustdroid")?;
    show("/run/rd", "/run/rd")?;
    // The applied icon pack. Its place here is not under /data, which is the application's own.
    if Path::new("/data/rd-looks").is_dir() {
        show("/data/rd-looks", "/looks")?;
    }
    show(&format!("/data/apps/{id}"), "/app")?;
    // Where a program looks for itself, to name the frames of a stack in its crash report. A
    // link to it, and no more of `/proc`.
    link("/app/app", "/proc/self/exe")?;
    lend(&own_data(id, uid)?, "/data")?;
    // Where names are looked up. The list is replaced as the network changes, so it is linked to
    // rather than shown.
    if internet {
        show("/etc/hosts", "/etc/hosts")?;
        link("/run/rd/resolv.conf", "/etc/resolv.conf")?;
    }
    let shared = manifest.shared_files;
    if shared {
        make_shared()?;
        lend(SHARED, "/shared")?;
        if Path::new("/sdcard").is_dir() {
            lend("/sdcard", "/sdcard")?;
        }
    }
    // Part of the image and the same on every device, so there is nothing private in them.
    // Each user's permissions still apply.
    if id == FILES {
        show("/etc", "/system/etc")?;
        show("/usr", "/system/usr")?;
    }
    view::enter()?;

    for (resource, most) in [
        (Resource::RLIMIT_NOFILE, 64),
        (Resource::RLIMIT_NPROC, 64),
        (Resource::RLIMIT_AS, 512 << 20),
        (Resource::RLIMIT_CORE, 0),
    ] {
        setrlimit(resource, most, most)?;
    }
    let groups: &[Gid] = if shared {
        &[Gid::from_raw(ids::SHARED_FILES)]
    } else {
        &[]
    };
    setgroups(groups)?;
    setgid(Gid::from_raw(uid))?;
    setuid(Uid::from_raw(uid))?;
    set_no_new_privs()?;
    Ok(internet)
}

/// Returns only if something failed.
pub fn run(id: &str, uid: u32) -> String {
    let prepared = confine(id, uid).and_then(|internet| {
        // Opened before the filter, as `/dev/null` is part of the view by now.
        let input = File::open("/dev/null")?;
        Ok((input, filter::programs(internet)?))
    });
    match prepared {
        // In order: the last of them may not allow adding another.
        Ok((input, programs)) => match programs
            .iter()
            .try_for_each(|program| seccompiler::apply_filter(program))
        {
            // Not the console's input: nothing typed there is for an application.
            Ok(()) => Command::new("/app/app")
                .env_clear()
                .stdin(Stdio::from(input))
                .exec()
                .to_string(),
            Err(error) => format!("cannot filter system calls: {error}"),
        },
        Err(error) => format!("cannot confine {id}: {error}"),
    }
}
