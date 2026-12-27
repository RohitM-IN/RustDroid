//! Starts one installed application with as little as it can work with. Init runs this as root:
//! `rd-sandbox ID UID`. It builds the application's view of the system, becomes its user, limits
//! what it may ask of the kernel, and then becomes the application.
//!
//! The application sees its own directory at `/app`, the system fonts, the service sockets,
//! `/dev/null` and, at `/data`, a directory of its own to write to. One whose manifest says
//! `shared_files` also has `/shared`, and `/sdcard` if there is a card. Files alone sees the
//! system's `/etc` and `/usr`, read only, under `/system`. Nothing else exists for it, and it has no network.

#[cfg(target_os = "linux")]
mod filter;

#[cfg(target_os = "linux")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let error = match args.as_slice() {
        [id, uid] => match uid.parse() {
            Ok(uid) => linux::run(id, uid),
            Err(_) => "not a user ID".into(),
        },
        _ => "usage: rd-sandbox ID UID".into(),
    };
    println!("[SANDBOX] {error}");
    std::process::exit(1);
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use crate::filter;
    use nix::mount::{MsFlags, mount};
    use nix::sched::{CloneFlags, unshare};
    use nix::sys::prctl::set_no_new_privs;
    use nix::sys::resource::{Resource, setrlimit};
    use nix::unistd::{Gid, Uid, chdir, chown, chroot, setgid, setgroups, setuid};
    use rd_interfaces::ids;
    use rd_package::Manifest;
    use std::error::Error;
    use std::fs::{self, File, Permissions};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// Where the new view is put together. Mounted over, so nothing is written to it.
    const ROOT: &str = "/run/rd-sandbox";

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

    /// What applications that ask for it read and write together.
    const SHARED: &str = "/data/shared";

    /// Whether this application's manifest asks for the shared folder. Makes the folder, which
    /// only its group may enter.
    fn shares(id: &str) -> Result<bool, Box<dyn Error>> {
        let manifest = fs::read(format!("/data/apps/{id}/manifest.toml"))?;
        if !Manifest::parse(&manifest)?.shared_files {
            return Ok(false);
        }
        fs::create_dir_all(SHARED)?;
        chown(
            Path::new(SHARED),
            None,
            Some(Gid::from_raw(ids::SHARED_FILES)),
        )?;
        // New files belong to the group, whoever makes them.
        fs::set_permissions(SHARED, Permissions::from_mode(0o2770))?;
        Ok(true)
    }

    /// Shows `source` at `target`, to be written to but never run from.
    fn lend(source: &str, target: &str) -> Result<(), Box<dyn Error>> {
        let target = format!("{ROOT}{target}");
        fs::create_dir_all(&target)?;
        let none = None::<&str>;
        mount(Some(source), target.as_str(), none, MsFlags::MS_BIND, none)?;
        let flags = MsFlags::MS_REMOUNT
            | MsFlags::MS_BIND
            | MsFlags::MS_NOEXEC
            | MsFlags::MS_NOSUID
            | MsFlags::MS_NODEV;
        mount(none, target.as_str(), none, flags, none)?;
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

    /// Shows `source` at `target` inside the new view, read only.
    fn show(source: &str, target: &str) -> Result<(), Box<dyn Error>> {
        let target = format!("{ROOT}{target}");
        if Path::new(source).is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            File::create(&target)?;
        }
        let none = None::<&str>;
        mount(Some(source), target.as_str(), none, MsFlags::MS_BIND, none)?;
        let mut flags =
            MsFlags::MS_REMOUNT | MsFlags::MS_BIND | MsFlags::MS_RDONLY | MsFlags::MS_NOSUID;
        // A device node is of no use where devices are refused.
        if source != "/dev/null" {
            flags |= MsFlags::MS_NODEV;
        }
        mount(none, target.as_str(), none, flags, none)?;
        Ok(())
    }

    fn confine(id: &str, uid: u32) -> Result<(), Box<dyn Error>> {
        if !plain(id) || uid == 0 {
            return Err("refused".into());
        }
        let none = None::<&str>;
        unshare(
            CloneFlags::CLONE_NEWNS
                | CloneFlags::CLONE_NEWNET
                | CloneFlags::CLONE_NEWIPC
                | CloneFlags::CLONE_NEWUTS,
        )?;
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
        fs::create_dir_all(format!("{ROOT}/dev"))?;
        show("/dev/null", "/dev/null")?;
        show("/usr/share/rustdroid", "/usr/share/rustdroid")?;
        show("/run/rd", "/run/rd")?;
        show(&format!("/data/apps/{id}"), "/app")?;
        lend(&own_data(id, uid)?, "/data")?;
        let shared = shares(id)?;
        if shared {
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
        // The view itself cannot be written to either.
        let read_only = MsFlags::MS_REMOUNT | MsFlags::MS_RDONLY | flags;
        mount(none, ROOT, none, read_only, none)?;

        // An initramfs root cannot be pivoted away from; moving the view over it does as well.
        chdir(ROOT)?;
        mount(Some("."), "/", none, MsFlags::MS_MOVE, none)?;
        chroot(".")?;
        chdir("/")?;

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
        Ok(())
    }

    /// Returns only if something failed.
    pub fn run(id: &str, uid: u32) -> String {
        let prepared = confine(id, uid).and_then(|()| {
            // Opened before the filter, as `/dev/null` is part of the view by now.
            let input = File::open("/dev/null")?;
            Ok((input, filter::program()?))
        });
        match prepared {
            Ok((input, program)) => match seccompiler::apply_filter(&program) {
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
}
