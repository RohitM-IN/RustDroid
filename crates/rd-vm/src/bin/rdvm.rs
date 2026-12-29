//! Creates, flashes and boots virtual devices. Run through `scripts/rdvm.sh`, which starts it in
//! the repository's directory.
//!
//! ```text
//! rdvm create NAME
//! rdvm flash NAME ROM
//! rdvm boot NAME [--until-ready]
//! rdvm status NAME
//! rdvm rollback NAME [--restore-data]
//! ```

use rd_interfaces::boot::{FAILED, SUCCESS};
use rd_vm::{Device, Slot};
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "usage: rdvm create NAME | flash NAME ROM | boot NAME [--until-ready] | status NAME | \
     rollback NAME [--restore-data]";
/// Longer than the system itself waits, so that its own report is heard.
const LIMIT: Duration = Duration::from_secs(240);

fn devices() -> PathBuf {
    std::env::var_os("RD_DEVICES").map_or_else(|| "dist/devices".into(), PathBuf::from)
}

fn name(device: &Device, slot: Slot) -> String {
    let version = device.state.version(slot).unwrap_or("nothing");
    format!("slot {} ({version})", slot.directory())
}

fn flash(device: &mut Device, rom: &str) -> Result<()> {
    let mut contents = Vec::new();
    fs::File::open(rom)
        .map_err(|e| format!("{rom}: {e}"))?
        .take(rd_rom::MAX_ROM as u64 + 1)
        .read_to_end(&mut contents)?;
    let slot = device.flash(&rd_rom::verify(&contents)?)?;
    println!("[RDVM] flashed {}; it boots next", name(device, slot));
    Ok(())
}

/// Runs a slot until QEMU ends. A pending system becomes the active one as soon as it reports
/// success; says whether this boot did.
fn run(device: &mut Device, slot: Slot, until_ready: bool) -> Result<bool> {
    let control = device.path("control.log");
    // What an earlier boot reported must not be read as this one's.
    fs::write(&control, "")?;
    let cmdline = fs::read_to_string(device.path(slot.directory()).join("cmdline"))?;
    // A device has the browser of the system flashed into it, never one lying about in `dist/`.
    let browser = device.path(slot.directory()).join("browser.img");
    let browser = if browser.is_file() {
        browser.into_os_string()
    } else {
        "none".into()
    };
    let mut qemu = Command::new("scripts/qemu.sh")
        .env("RD_BROWSER_DISK", browser)
        .env("RD_KERNEL", device.path(slot.directory()).join("kernel"))
        .env(
            "RD_INITRAMFS",
            device.path(slot.directory()).join("initramfs"),
        )
        .env("RD_CMDLINE", cmdline)
        .env("RD_DATA_DISK", device.path("data.img"))
        .env("RD_CONTROL", &control)
        .spawn()?;

    let pending = device.state.pending == Some(slot);
    let started = Instant::now();
    let mut succeeded = false;
    loop {
        let ended = qemu.try_wait()?.is_some();
        let said = fs::read_to_string(&control).unwrap_or_default();
        if !succeeded && said.lines().any(|line| line == SUCCESS) {
            succeeded = true;
            if pending {
                device.state.succeeded();
                device.save()?;
                println!("\r\n[RDVM] {} is now the system\r", name(device, slot));
            }
            if until_ready {
                break;
            }
        }
        if ended {
            return Ok(succeeded);
        }
        let failed = said.lines().any(|line| line == FAILED);
        // Only a system on trial, or a boot that is waited for, is cut short.
        if !succeeded && (pending || until_ready) && (failed || started.elapsed() >= LIMIT) {
            println!("\r\n[RDVM] the boot failed\r");
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    qemu.kill()?;
    qemu.wait()?;
    Ok(succeeded)
}

fn boot(device: &mut Device, until_ready: bool) -> Result<()> {
    loop {
        if let Some(slot) = device.state.give_up() {
            device.save()?;
            let restored = device.restore_data()?;
            println!(
                "[RDVM] {} did not boot and is dropped{}",
                name(device, slot),
                if restored { "; data restored" } else { "" }
            );
        }
        let slot = device
            .state
            .next()
            .ok_or("there is no system to boot: flash one")?;
        let pending = device.state.pending == Some(slot);
        if pending {
            device.prepare_data()?;
            // Counted before, so that a boot that takes this program with it still counts.
            device.state.attempts += 1;
            device.save()?;
        }
        println!("[RDVM] booting {}", name(device, slot));
        let succeeded = run(device, slot, until_ready)?;
        if succeeded {
            return Ok(());
        }
        if !pending {
            return if until_ready {
                Err("the system did not boot".into())
            } else {
                Ok(())
            };
        }
        println!("[RDVM] {} did not report success", name(device, slot));
    }
}

fn status(device: &Device) {
    let state = &device.state;
    for (label, slot) in [
        ("active  ", state.active),
        ("pending ", state.pending),
        ("previous", state.previous),
    ] {
        let value = slot.map_or_else(|| "none".into(), |slot| name(device, slot));
        println!("{label} {value}");
    }
    if let Some(developer) = &state.developer {
        println!("developer {developer}");
    }
}

fn roll_back(device: &mut Device, restore: bool) -> Result<()> {
    // A system on trial has had the data; the one before it gets its own back.
    let tried = device.state.pending.is_some() && device.state.attempts > 0;
    if !device.state.roll_back() {
        return Err("there is nothing to go back to".into());
    }
    if restore || tried {
        let restored = device.restore_data()?;
        if restore && !restored {
            return Err("there is no copy of the data to restore".into());
        }
    }
    device.save()?;
    status(device);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let open = |name: &str| Device::open(&devices(), name);
    let result: Result<()> = (|| match words[..] {
        ["create", device] => Ok(Device::create(&devices(), device)?),
        ["flash", device, rom] => flash(&mut open(device)?, rom),
        ["boot", device] => boot(&mut open(device)?, false),
        ["boot", device, "--until-ready"] => boot(&mut open(device)?, true),
        ["status", device] => {
            status(&open(device)?);
            Ok(())
        }
        ["rollback", device] => roll_back(&mut open(device)?, false),
        ["rollback", device, "--restore-data"] => roll_back(&mut open(device)?, true),
        _ => Err(USAGE.into()),
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rdvm: {error}");
            ExitCode::FAILURE
        }
    }
}
