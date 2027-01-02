//! The developer tool: talks to a device from the computer.

use rd_debug::{CHUNK, Frames, Package, Reply, Request, frame};
use rd_interfaces::log::{Kind, Record};
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: rdb [-s ADDRESS] COMMAND

  info                     what the device runs
  list                     installed applications
  install FILE.rdpkg       install or update one
  uninstall ID             remove one
  start ID | stop ID       open one, or force it to stop
  logcat [-f]              the log; with -f, and what follows
  crashes                  what has ended when it should not have
  ls [FOLDER]              among the shared files
  push FILE [PATH]         copy to the shared files
  pull PATH [FILE]         copy from them

ADDRESS, or RDB_DEVICE, is a Unix socket's path or HOST:PORT. The emulator started by
scripts/qemu.sh listens on /tmp/rd-debug-rustdroid-data.sock unless RD_DEBUG says otherwise.";

const USUAL: &str = "/tmp/rd-debug-rustdroid-data.sock";
/// How long the device is given for one request.
const PATIENCE: Duration = Duration::from_secs(30);

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

struct Device {
    stream: Box<dyn Stream>,
    frames: Frames,
    number: u32,
}

fn said(error: io::Error) -> String {
    error.to_string()
}

fn connect(address: &str) -> Result<Box<dyn Stream>, String> {
    let second = Some(Duration::from_secs(1));
    let failed = |e: io::Error| format!("no device at {address}: {e}");
    #[cfg(unix)]
    if address.contains('/') {
        let stream = std::os::unix::net::UnixStream::connect(address).map_err(failed)?;
        stream.set_read_timeout(second).map_err(said)?;
        return Ok(Box::new(stream));
    }
    let stream = TcpStream::connect(address).map_err(failed)?;
    stream.set_read_timeout(second).map_err(said)?;
    Ok(Box::new(stream))
}

impl Device {
    fn ask(&mut self, request: &Request) -> Result<Reply, String> {
        self.number = self.number.wrapping_add(1);
        let sent = frame(self.number, request).ok_or("that is too long")?;
        self.stream.write_all(&sent).map_err(said)?;
        let until = Instant::now() + PATIENCE;
        let mut buffer = [0; 8 * 1024];
        loop {
            while let Some((number, reply)) = self.frames.take::<Reply>() {
                // Others are answers to a program that has gone.
                if number == self.number {
                    return match reply {
                        Reply::Failed(why) => Err(why),
                        reply => Ok(reply),
                    };
                }
            }
            match self.stream.read(&mut buffer) {
                Ok(0) => return Err("the device has gone".into()),
                Ok(read) => self.frames.add(&buffer[..read]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(said(e)),
            }
            if Instant::now() > until {
                return Err("the device does not answer".into());
            }
        }
    }

    fn done(&mut self, request: &Request) -> Result<(), String> {
        self.ask(request).map(|_| ())
    }

    fn install(&mut self, file: &str) -> Result<(), String> {
        let package = std::fs::read(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        if package.is_empty() {
            return Err(format!("{file} is empty"));
        }
        for (at, part) in package.chunks(CHUNK).enumerate() {
            self.done(&Request::Upload {
                offset: (at * CHUNK) as u64,
                data: part.to_vec(),
            })?;
        }
        match self.ask(&Request::Install)? {
            Reply::Installed(Package { id, version, .. }) => {
                println!("Installed {id} {version}");
                Ok(())
            }
            _ => Err("an unexpected reply".into()),
        }
    }

    fn push(&mut self, file: &str, path: &str) -> Result<(), String> {
        let failed = |e: io::Error| format!("cannot read {file}: {e}");
        let mut source = File::open(file).map_err(failed)?;
        let mut offset = 0;
        loop {
            let mut data = Vec::new();
            let part = (&mut source).take(CHUNK as u64);
            part.take(CHUNK as u64)
                .read_to_end(&mut data)
                .map_err(failed)?;
            let (length, last) = (data.len() as u64, data.len() < CHUNK);
            self.done(&Request::Push {
                path: path.into(),
                offset,
                data,
                last,
            })?;
            offset += length;
            if last {
                println!("Pushed {offset} bytes to {path}");
                return Ok(());
            }
        }
    }

    fn pull(&mut self, path: &str, file: &str) -> Result<(), String> {
        let mut data = Vec::new();
        loop {
            let offset = data.len() as u64;
            match self.ask(&Request::Pull {
                path: path.into(),
                offset,
            })? {
                Reply::Data(part) if part.is_empty() => break,
                Reply::Data(part) => data.extend(part),
                _ => return Err("an unexpected reply".into()),
            }
        }
        std::fs::write(file, &data).map_err(|e| format!("cannot write {file}: {e}"))?;
        println!("Pulled {} bytes to {file}", data.len());
        Ok(())
    }

    /// The records newer than `after`, oldest first.
    fn records(&mut self, kind: Kind, after: u64) -> Result<Vec<Record>, String> {
        match self.ask(&Request::Logs { kind, after })? {
            Reply::Logs(mut records) => {
                records.reverse();
                Ok(records)
            }
            _ => Err("an unexpected reply".into()),
        }
    }

    fn logs(&mut self, kind: Kind, follow: bool) -> Result<(), String> {
        let mut after = 0;
        loop {
            for record in self.records(kind, after)? {
                println!("{}", line(&record));
                after = record.sequence;
            }
            if !follow {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn run(&mut self, command: &[&str]) -> Result<(), String> {
        let last = |path: &str| {
            let name = Path::new(path).file_name();
            name.map(|name| name.to_string_lossy().into_owned())
                .ok_or_else(|| format!("{path} names no file"))
        };
        match *command {
            ["info"] => match self.ask(&Request::Info)? {
                Reply::Info(info) => println!("{} {}", info.name, info.version),
                _ => return Err("an unexpected reply".into()),
            },
            ["list"] => match self.ask(&Request::Packages)? {
                Reply::Packages(all) => {
                    for app in all {
                        let system = if app.system { "  system" } else { "" };
                        println!("{}  {}  {}{system}", app.id, app.version, app.name);
                    }
                }
                _ => return Err("an unexpected reply".into()),
            },
            ["install", file] => self.install(file)?,
            ["uninstall", id] => self.done(&Request::Uninstall(id.into()))?,
            ["start", id] => self.done(&Request::Start(id.into()))?,
            ["stop", id] => self.done(&Request::Stop(id.into()))?,
            ["logcat"] => self.logs(Kind::Log, false)?,
            ["logcat", "-f"] => self.logs(Kind::Log, true)?,
            ["crashes"] => self.logs(Kind::Crash, false)?,
            ["ls"] | ["ls", _] => {
                let folder = command.get(1).copied().unwrap_or_default();
                match self.ask(&Request::Files(folder.into()))? {
                    Reply::Files(files) => {
                        for file in files {
                            match file.folder {
                                true => println!("{:>10}  {}/", "", file.name),
                                false => println!("{:>10}  {}", file.size, file.name),
                            }
                        }
                    }
                    _ => return Err("an unexpected reply".into()),
                }
            }
            ["push", file] => self.push(file, &last(file)?)?,
            ["push", file, path] => self.push(file, path)?,
            ["pull", path] => self.pull(path, &last(path)?)?,
            ["pull", path, file] => self.pull(path, file)?,
            _ => return Err(USAGE.into()),
        }
        Ok(())
    }
}

/// A record on one line: when, in UTC, who, and what.
fn line(record: &Record) -> String {
    let seconds = record.time_ms / 1000 % 86_400;
    format!(
        "{:02}:{:02}:{:02}.{:03}  {:<5} uid={} pid={}: {}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        record.time_ms % 1000,
        format!("{:?}", record.level),
        record.uid,
        record.pid,
        // The parts of a crash report, a line each.
        record.message.replace(" | ", "\n    ")
    )
}

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut address = std::env::var("RDB_DEVICE").unwrap_or_else(|_| USUAL.into());
    if arguments.len() >= 2 && arguments[0] == "-s" {
        address = arguments.remove(1);
        arguments.remove(0);
    }
    let command: Vec<&str> = arguments.iter().map(String::as_str).collect();
    if command.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    // Differs from the last run's, whose replies may still be on the way.
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let number = now.map_or(0, |passed| passed.subsec_nanos());
    let done = connect(&address).and_then(|stream| {
        let mut device = Device {
            stream,
            frames: Frames::default(),
            number,
        };
        device.run(&command)
    });
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }
}
