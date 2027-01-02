//! Does on the device what the developer tool asks, while debugging is switched on.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    device::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod device {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use rd_debug::{CHUNK, File as Listed, Frames, Info, Package, Reply, Request, frame};
    use rd_interfaces::boot::DEBUG_DEVICE as DEVICE;
    use rd_interfaces::config::DEBUGGING;
    use rd_interfaces::{apps, config, log, packages};
    use rd_service::{Error, connect};
    use rustix::fs::{AtFlags, CWD, Mode, OFlags, ResolveFlags};
    use std::fs::{self, File};
    use std::io::{self, Read, Seek, SeekFrom, Write};
    use std::os::fd::{AsFd, OwnedFd};
    use std::path::{Component, Path};
    use std::thread;
    use std::time::Duration;

    const SHARED: &str = "/data/shared";
    const UPLOAD: &str = "/data/rd-debugd/package";
    const PACKAGE: u64 = 32 << 20;
    /// How long the rest of a frame is waited for, in milliseconds.
    const REST: u16 = 1000;
    /// The most names of a folder that fit a reply.
    const NAMES: usize = 500;

    type Done = Result<Reply, String>;

    fn said(error: impl ToString) -> String {
        error.to_string()
    }

    fn call<M: rd_ipc_core::Method>(service: &str, args: &M::Args) -> Result<M::Reply, String> {
        let reply = connect(service).and_then(|mut c| Ok::<_, Error>(c.invoke::<M>(args)?));
        reply.map_err(said)
    }

    /// Whether the user has debugging switched on. Not, if that cannot be learnt.
    fn on() -> bool {
        let set = call::<config::Get>(config::NAME, &DEBUGGING.into());
        set.is_ok_and(|value| value.as_deref() == Some("on"))
    }

    /// A path among the shared files: names, and nothing that leads elsewhere.
    fn within(path: &str) -> Result<&Path, String> {
        let path = Path::new(path.trim_matches('/'));
        let plain = |c| matches!(c, Component::Normal(_));
        match path.components().all(plain) {
            true => Ok(path),
            false => Err("that is not a path among the shared files".into()),
        }
    }

    /// Opens among the shared files. Applications write there, so no link is followed.
    fn open(path: &Path, flags: OFlags) -> Result<OwnedFd, String> {
        let root = rustix::fs::openat(CWD, SHARED, OFlags::PATH | OFlags::DIRECTORY, Mode::empty());
        let root = root.map_err(said)?;
        let path = match path.as_os_str().is_empty() {
            true => Path::new("."),
            false => path,
        };
        let mode = match flags.contains(OFlags::CREATE) {
            true => Mode::from_raw_mode(0o660),
            false => Mode::empty(),
        };
        let resolve = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS;
        let mut flags = flags | OFlags::CLOEXEC;
        // So that what is not a file cannot hold the service up. A handle for the path alone
        // takes no such flag.
        if !flags.contains(OFlags::PATH) {
            flags |= OFlags::NONBLOCK;
        }
        rustix::fs::openat2(&root, path, flags, mode, resolve).map_err(said)
    }

    fn regular(file: OwnedFd) -> Result<File, String> {
        let file = File::from(file);
        match file.metadata().map_err(said)?.is_file() {
            true => Ok(file),
            false => Err("that is not a file".into()),
        }
    }

    fn files(path: &str) -> Done {
        let folder = open(within(path)?, OFlags::RDONLY | OFlags::DIRECTORY)?;
        let mut listed = Vec::new();
        for entry in rustix::fs::Dir::read_from(&folder).map_err(said)? {
            let entry = entry.map_err(said)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || listed.len() == NAMES {
                continue;
            }
            let found = rustix::fs::statat(&folder, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW);
            let found = found.map_err(said)?;
            let kind = rustix::fs::FileType::from_raw_mode(found.st_mode);
            listed.push(Listed {
                name,
                folder: kind.is_dir(),
                size: found.st_size.unsigned_abs(),
            });
        }
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Reply::Files(listed))
    }

    fn pull(path: &str, offset: u64) -> Done {
        let mut file = regular(open(within(path)?, OFlags::RDONLY)?)?;
        file.seek(SeekFrom::Start(offset)).map_err(said)?;
        let mut data = Vec::new();
        file.take(CHUNK as u64)
            .read_to_end(&mut data)
            .map_err(said)?;
        Ok(Reply::Data(data))
    }

    /// Writes to a hidden file beside the one named, which takes its place when all is there.
    fn push(path: &str, offset: u64, data: &[u8], last: bool) -> Done {
        let path = within(path)?;
        let name = path.file_name().ok_or("that names no file")?;
        let parent = path.parent().unwrap_or(Path::new(""));
        let folder = open(parent, OFlags::PATH | OFlags::DIRECTORY)?;
        let part = format!(".{}.rdb", name.to_string_lossy());
        let mut flags = OFlags::WRONLY;
        if offset == 0 {
            let _ = rustix::fs::unlinkat(&folder, &part, AtFlags::empty());
            flags |= OFlags::CREATE | OFlags::EXCL;
        }
        let mut file = regular(open(&parent.join(&part), flags)?)?;
        if file.metadata().map_err(said)?.len() != offset {
            return Err("a part of the file is missing".into());
        }
        file.seek(SeekFrom::Start(offset)).map_err(said)?;
        file.write_all(data).map_err(said)?;
        if last {
            file.sync_all().map_err(said)?;
            rustix::fs::renameat(&folder, &part, &folder, name).map_err(said)?;
        }
        Ok(Reply::Done)
    }

    fn upload(offset: u64, data: &[u8]) -> Done {
        let mut options = File::options();
        options.write(true).create(true).truncate(offset == 0);
        let mut file = options.open(UPLOAD).map_err(said)?;
        if file.metadata().map_err(said)?.len() != offset {
            return Err("a part of the package is missing".into());
        }
        if offset + data.len() as u64 > PACKAGE {
            return Err("the package is too large".into());
        }
        file.seek(SeekFrom::Start(offset)).map_err(said)?;
        file.write_all(data).map_err(said)?;
        Ok(Reply::Done)
    }

    fn package(app: packages::Installed) -> Package {
        Package {
            id: app.id,
            name: app.name,
            version: app.version,
            system: app.system,
        }
    }

    fn install() -> Done {
        let file = File::open(UPLOAD).map_err(|_| "no package has been uploaded")?;
        let mut service = connect(packages::NAME).map_err(said)?;
        let installed = service.invoke_with_files::<packages::Install>(&(), &[file.as_fd()]);
        let _ = fs::remove_file(UPLOAD);
        Ok(Reply::Installed(package(installed.map_err(said)?)))
    }

    fn serve(request: Request) -> Done {
        match request {
            Request::Info => Ok(Reply::Info(Info {
                name: rd_common::OS_NAME.into(),
                version: env!("CARGO_PKG_VERSION").into(),
            })),
            Request::Packages => {
                let all = call::<packages::List>(packages::NAME, &())?;
                Ok(Reply::Packages(all.into_iter().map(package).collect()))
            }
            Request::Upload { offset, data } => upload(offset, &data),
            Request::Install => install(),
            Request::Uninstall(id) => {
                call::<packages::Remove>(packages::NAME, &id)?;
                Ok(Reply::Done)
            }
            Request::Start(id) => {
                call::<apps::Open>(apps::NAME, &id)?;
                Ok(Reply::Done)
            }
            Request::Stop(id) => {
                call::<apps::Stop>(apps::NAME, &id)?;
                Ok(Reply::Done)
            }
            Request::Logs { kind, after } => {
                let mut found = call::<log::Read>(log::NAME, &(kind, None))?;
                found.retain(|record| record.sequence > after);
                // Leaves room for the frame around them.
                let mut size = 0;
                found.retain(|record| {
                    size += record.message.len() + 48;
                    size < CHUNK
                });
                Ok(Reply::Logs(found))
            }
            Request::Files(path) => files(&path),
            Request::Push {
                path,
                offset,
                data,
                last,
            } => push(&path, offset, &data, last),
            Request::Pull { path, offset } => pull(&path, offset),
        }
    }

    fn answer(port: &mut File, number: u32, request: Request) {
        let reply = match on() {
            true => serve(request),
            false => Err("debugging is switched off on the device".into()),
        };
        let reply = reply.unwrap_or_else(Reply::Failed);
        let sent = frame(number, &reply).or_else(|| {
            let large = Reply::Failed("the reply is too large".into());
            frame(number, &large)
        });
        // Fails if the computer has gone, which is nothing to end over.
        if let Some(sent) = sent {
            let _ = port.write_all(&sent);
        }
    }

    pub fn run() -> io::Result<()> {
        if !Path::new(DEVICE).exists() {
            loop {
                thread::park();
            }
        }
        let mut port = File::options().read(true).write(true).open(DEVICE)?;
        let mut frames = Frames::default();
        let mut buffer = vec![0; 8 * 1024];
        loop {
            let patience = match frames.waiting() {
                true => PollTimeout::from(REST),
                false => PollTimeout::NONE,
            };
            let mut ready = [PollFd::new(port.as_fd(), PollFlags::POLLIN)];
            if poll(&mut ready, patience)? == 0 {
                // The rest of that frame is not coming.
                frames.clear();
                continue;
            }
            let read = port.read(&mut buffer)?;
            if read == 0 {
                // No computer at the other end.
                frames.clear();
                thread::sleep(Duration::from_millis(200));
                continue;
            }
            frames.add(&buffer[..read]);
            while let Some((number, request)) = frames.take::<Request>() {
                answer(&mut port, number, request);
            }
        }
    }
}
