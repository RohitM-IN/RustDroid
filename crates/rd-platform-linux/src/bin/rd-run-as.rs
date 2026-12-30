//! `rd-run-as UID GID GROUP PROGRAM [ARGUMENT...]`: becomes that user, in that group besides its
//! own, and then the program. Init starts it as root for a service that needs a second group,
//! which the standard library cannot give a process it starts. The service never runs as root.

#[cfg(target_os = "linux")]
fn main() {
    use nix::unistd::{Gid, Uid, setgid, setgroups, setuid};
    use std::os::unix::process::CommandExt;

    fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut args = std::env::args().skip(1);
        let mut id = || -> Result<u32, Box<dyn std::error::Error>> {
            Ok(args.next().ok_or("too few arguments")?.parse()?)
        };
        let (uid, gid, group) = (id()?, id()?, id()?);
        let program = args.next().ok_or("no program")?;
        if uid == 0 || gid == 0 || group == 0 {
            return Err("root is not given this way".into());
        }
        // The groups first: once the user is changed they can no longer be.
        setgroups(&[Gid::from_raw(group)])?;
        setgid(Gid::from_raw(gid))?;
        setuid(Uid::from_raw(uid))?;
        Err(std::process::Command::new(program).args(args).exec().into())
    }

    if let Err(error) = run() {
        eprintln!("[RUN-AS] {error}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
