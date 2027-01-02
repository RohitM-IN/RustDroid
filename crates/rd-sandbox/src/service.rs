//! Shutting a system service in. Unlike an application, a service keeps its user, its sockets
//! and, where it needs it, the network; what it loses is sight of every file it has no use for,
//! and the system calls that would change the system itself.

use crate::filter;
use crate::limits::{self, Limits};
use crate::view::{self, ROOT, lend, show};
use nix::mount::{MsFlags, mount};
use nix::sched::{CloneFlags, unshare};
use nix::sys::prctl::set_no_new_privs;
use nix::sys::resource::{Resource, setrlimit};
use nix::unistd::{Gid, Uid, setgid, setgroups, setuid};
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// What one service may see and do.
struct Profile {
    /// Files and folders it may read. One that is not there is left out.
    read: &'static [&'static str],
    /// Folders it may write to, though not run programs from.
    write: &'static [&'static str],
    /// Folders in memory of its own, empty at every start.
    scratch: &'static [&'static str],
    network: bool,
    /// Whether it sees the processes of other users, as one checking a caller's groups must.
    sees_others: bool,
    limits: Option<Limits>,
}

/// Every service has these: the system's own programs and libraries, which are the same on
/// every device and hold nothing private.
const SYSTEM: [&str; 4] = ["/usr", "/bin", "/lib", "/lib64"];
/// The applied icon pack, which every program draws from.
const LOOKS: &str = "/data/rd-looks";
const DEVICES: [&str; 4] = ["/dev/null", "/dev/zero", "/dev/random", "/dev/urandom"];

fn profile(name: &str) -> Option<Profile> {
    let closed = Profile {
        read: &[],
        write: &[],
        scratch: &[],
        network: false,
        sees_others: false,
        limits: None,
    };
    Some(match name {
        // Pages from anywhere run in it.
        "browser" => Profile {
            read: &[
                "/opt/browser",
                "/etc/rustdroid/browser.sh",
                "/etc/hosts",
                "/etc/nsswitch.conf",
                "/etc/passwd",
                "/etc/group",
                "/sys/devices/system/cpu",
                "/run/rd",
            ],
            write: &["/data/rd-browser"],
            scratch: &["/tmp", "/dev/shm"],
            network: true,
            limits: Some(Limits {
                memory: 1200 << 20,
                tasks: 512,
                storage: Some(512 << 20),
            }),
            ..closed
        },
        "mediad" => Profile {
            read: &["/data/shared", "/sdcard"],
            write: &["/run/rd", "/data/rd-mediad"],
            sees_others: true,
            ..closed
        },
        // Copies the file the user chose, between the shared folders and the application's own.
        "picker" => Profile {
            write: &["/run/rd", "/data/shared", "/sdcard"],
            ..closed
        },
        "indexd" => Profile {
            read: &["/data/shared", "/sdcard"],
            write: &["/run/rd"],
            sees_others: true,
            ..closed
        },
        // Does what the developer tool asks over the serial port to the computer.
        "debugd" => Profile {
            read: &["/dev/rd-debug"],
            write: &["/run/rd", "/data/shared", "/data/rd-debugd"],
            ..closed
        },
        // Fetches for applications, into the folder they share.
        "downloadd" => Profile {
            read: &["/etc"],
            write: &["/run/rd", "/data/shared", "/data/rd-downloadd"],
            network: true,
            ..closed
        },
        // Talks to a theme store, and keeps what is downloaded from it.
        "themes" => Profile {
            // Packages carry looks, and files to import are on shared storage.
            read: &["/etc", "/data/apps", "/data/shared", "/sdcard"],
            write: &["/run/rd", "/data/rd-themes", "/data/rd-looks"],
            scratch: &["/tmp"],
            network: true,
            ..closed
        },
        "packaged" => Profile {
            write: &["/run/rd", "/data/apps"],
            ..closed
        },
        // Started as root, keeping only what it needs to configure the network, which
        // `wpa_supplicant` inherits from it.
        "netd" => Profile {
            read: &["/etc", "/sys"],
            write: &["/run/rd", "/data/rd-netd"],
            scratch: &["/tmp"],
            network: true,
            sees_others: true,
            limits: None,
        },
        _ => return None,
    })
}

fn build(profile: &Profile) -> Result<(), Box<dyn Error>> {
    let mut namespaces =
        CloneFlags::CLONE_NEWNS | CloneFlags::CLONE_NEWIPC | CloneFlags::CLONE_NEWUTS;
    if !profile.network {
        namespaces |= CloneFlags::CLONE_NEWNET;
    }
    unshare(namespaces)?;
    view::start()?;
    let there = |path: &&&str| Path::new(**path).exists();
    for path in SYSTEM
        .iter()
        .chain(&DEVICES)
        .chain(&[LOOKS])
        .chain(profile.read)
        .filter(there)
    {
        show(path, path)?;
    }
    for path in profile.write.iter().filter(there) {
        lend(path, path)?;
    }
    for path in profile.scratch {
        let target = format!("{ROOT}{path}");
        fs::create_dir_all(&target)?;
        let flags = MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC;
        let room = Some("size=64m,mode=1777");
        mount(Some("tmpfs"), target.as_str(), Some("tmpfs"), flags, room)?;
    }
    let proc = format!("{ROOT}/proc");
    fs::create_dir_all(&proc)?;
    let flags = MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC;
    let hidden = (!profile.sees_others).then_some("hidepid=2");
    mount(Some("proc"), proc.as_str(), Some("proc"), flags, hidden)?;
    if profile.network {
        // The network service writes it here, and may not have done yet.
        fs::create_dir_all(format!("{ROOT}/etc"))?;
        let resolver = format!("{ROOT}/etc/resolv.conf");
        if !Path::new(&resolver).exists() && !profile.read.contains(&"/etc") {
            symlink("/run/rd/resolv.conf", resolver)?;
        }
    }
    view::enter()
}

/// Who the service is to run as. User 0 is left as it is, for one that drops its own rights.
pub struct User {
    pub uid: u32,
    pub gid: u32,
    /// A group besides its own.
    pub also: Option<u32>,
}

/// Returns only if something failed.
pub fn run(name: &str, user: &User, program: &str, args: &[String]) -> String {
    let prepared = || -> Result<_, Box<dyn Error>> {
        let profile = profile(name).ok_or("there is no such profile")?;
        if let Some(limits) = profile.limits {
            limits::apply(name, user.uid, limits)?;
        }
        build(&profile)?;
        setrlimit(Resource::RLIMIT_CORE, 0, 0)?;
        if user.uid != 0 {
            let groups: Vec<Gid> = user.also.into_iter().map(Gid::from_raw).collect();
            setgroups(&groups)?;
            setgid(Gid::from_raw(user.gid))?;
            setuid(Uid::from_raw(user.uid))?;
        }
        set_no_new_privs()?;
        Ok(filter::refusing(profile.network)?)
    };
    match prepared() {
        Ok(filter) => match seccompiler::apply_filter(&filter) {
            Ok(()) => Command::new(program).args(args).exec().to_string(),
            Err(error) => format!("cannot filter system calls: {error}"),
        },
        Err(error) => format!("cannot confine {name}: {error}"),
    }
}
