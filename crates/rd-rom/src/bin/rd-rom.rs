//! Builds and checks ROM files. Runs on the developer's computer.
//!
//! ```text
//! rd-rom build KERNEL INITRAMFS KEY OUT [VERSION] [--browser DISK]
//! rd-rom verify ROM
//! ```
//!
//! Keys are those of `rd-pack keygen`.

use rd_rom::{About, MAX_ROM};
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// What `qemu-x86_64` is started with.
const CMDLINE: &str = "console=ttyS0 rdinit=/usr/bin/rd-init panic=1";

fn read(path: &Path) -> Result<Vec<u8>> {
    let named = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut contents = Vec::new();
    fs::File::open(path)
        .map_err(named)?
        .take(MAX_ROM as u64 + 1)
        .read_to_end(&mut contents)
        .map_err(named)?;
    Ok(contents)
}

fn build(args: &[String]) -> Result<()> {
    let (args, browser) = match args {
        [rest @ .., flag, disk] if flag == "--browser" => (rest, Some(disk)),
        _ => (args, None),
    };
    let [kernel, initramfs, key, out, rest @ ..] = args else {
        return Err("build KERNEL INITRAMFS KEY OUT [VERSION] [--browser DISK]".into());
    };
    let key = rd_package::parse_key(&fs::read_to_string(key)?).ok_or("not a key file")?;
    let about = About {
        version: rest.first().map_or(rd_common::OS_VERSION, |v| v).to_owned(),
        architecture: "x86_64".into(),
        profile: "qemu-x86_64".into(),
        cmdline: CMDLINE.into(),
    };
    let kernel = read(Path::new(kernel))?;
    let initramfs = read(Path::new(initramfs))?;
    let browser = browser.map(|disk| read(Path::new(disk))).transpose()?;
    let rom = rd_rom::build(&about, &kernel, &initramfs, browser.as_deref(), &key)?;
    fs::write(out, &rom)?;
    println!("wrote {out} ({} bytes)", rom.len());
    Ok(())
}

fn verify(path: &str) -> Result<()> {
    let bytes = read(Path::new(path))?;
    let rom = rd_rom::verify(&bytes)?;
    let about = &rom.about;
    println!(
        "RustDroid {} for {} ({})",
        about.version, about.profile, about.architecture
    );
    println!("developer {}", rd_package::hex(&rom.developer));
    println!("cmdline {}", about.cmdline);
    println!("{:>10}  kernel", rom.kernel.len());
    println!("{:>10}  initramfs", rom.initramfs.len());
    if let Some(browser) = rom.browser {
        println!("{:>10}  browser", browser.len());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((command, rest)) if command == "build" => build(rest),
        Some((command, [rom])) if command == "verify" => verify(rom),
        _ => Err(
            "usage: rd-rom build KERNEL INITRAMFS KEY OUT [VERSION] [--browser DISK] | verify ROM"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rd-rom: {error}");
            ExitCode::FAILURE
        }
    }
}
