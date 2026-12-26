//! Exercises every system service in a loop. The boot tests read its output.

#[cfg(target_os = "linux")]
fn main() {
    use rd_buffer::Buffer;
    use rd_interfaces::log::Level;
    use rd_interfaces::{config, display, events, hello, input, network, storage};
    use rd_service::{Error, connect, log};
    use std::os::fd::AsFd;
    use std::{thread, time::Duration};

    // `--poweroff-after N` asks for shutdown after N successful rounds.
    let args: Vec<String> = std::env::args().collect();
    let poweroff_after: Option<u64> = args
        .windows(2)
        .find(|pair| pair[0] == "--poweroff-after")
        .and_then(|pair| pair[1].parse().ok());

    fn round(number: u64) -> Result<String, Error> {
        let greeting = connect(hello::NAME)?.invoke::<hello::Greet>(&"probe".into())?;
        let name = connect(config::NAME)?.invoke::<config::Get>(&"os.name".into())?;
        let mut bus = connect(events::NAME)?;
        let sequence = bus.invoke::<events::Publish>(&("probe".into(), vec![]))?;
        let seen = bus.invoke::<events::Since>(&("probe".into(), sequence - 1))?;
        log(Level::Info, &format!("round {number} complete"));
        Ok(format!(
            "{greeting}; os={}; events={}",
            name.unwrap_or_default(),
            seen.len()
        ))
    }

    /// Counts boots in configuration, which shows whether changes are kept.
    fn count_boot() -> Result<u64, Error> {
        let mut client = connect(config::NAME)?;
        let previous = client.invoke::<config::Get>(&"boot.count".into())?;
        let count = previous.and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) + 1;
        client.invoke::<config::Set>(&("boot.count".into(), count.to_string()))?;
        Ok(count)
    }

    /// Exercises each hardware service once.
    fn check_hardware() -> Result<(), Error> {
        let mut screen = connect(display::NAME)?;
        let info = screen.invoke::<display::Info>(&())?;
        screen.invoke::<display::Fill>(&0x33_66_99)?;
        println!(
            "[PROBE] display filled: {}x{} {}bpp",
            info.width, info.height, info.bits_per_pixel
        );
        // Four coloured quarters, drawn here and shown by the display service.
        let buffer = Buffer::new(200, 120)?;
        let mut pixels = Vec::new();
        for row in 0..120 {
            for column in 0..200 {
                let colour: u32 = match (column < 100, row < 60) {
                    (true, true) => 0xFF0000,
                    (false, true) => 0x00FF00,
                    (true, false) => 0x0000FF,
                    (false, false) => 0xFFFFFF,
                };
                pixels.extend_from_slice(&colour.to_le_bytes());
            }
        }
        buffer.write(&pixels)?;
        let at = display::Placement {
            x: 800,
            y: 500,
            width: 200,
            height: 120,
        };
        screen.invoke_with_files::<display::Show>(&at, &[buffer.as_fd()])?;
        println!("[PROBE] buffer shown");
        let interfaces = connect(network::NAME)?.invoke::<network::Interfaces>(&())?;
        let names: Vec<_> = interfaces.iter().map(|i| i.name.as_str()).collect();
        println!("[PROBE] network: {}", names.join(" "));
        for volume in connect(storage::NAME)?.invoke::<storage::Volumes>(&())? {
            println!(
                "[PROBE] storage {}: {} MiB free",
                volume.mount_point,
                volume.available_bytes >> 20
            );
        }
        Ok(())
    }

    /// Prints keys and buttons pressed since `after` and returns the latest sequence number.
    fn read_keys(mut after: u64) -> Result<u64, Error> {
        const BTN_LEFT: u16 = 272;
        for key in connect(input::NAME)?.invoke::<input::Since>(&after)? {
            after = key.sequence;
            if key.value != 1 {
                continue;
            }
            match key.pointer {
                Some((x, y)) if key.code == BTN_LEFT => {
                    let screen = connect(display::NAME)?.invoke::<display::Info>(&())?;
                    let pixel =
                        |v: u16, size: u32| (u64::from(v) * u64::from(size - 1) + 32767) / 65535;
                    println!(
                        "[PROBE] click at {},{}",
                        pixel(x, screen.width),
                        pixel(y, screen.height)
                    );
                }
                _ => println!("[PROBE] key {} pressed on {}", key.code, key.device),
            }
        }
        Ok(after)
    }

    let mut hardware_checked = false;
    let mut last_key = 0;
    let mut successes = 0;
    let mut counted = false;
    loop {
        if !counted && successes > 0 {
            match count_boot() {
                Ok(count) => {
                    println!("[PROBE] boot.count = {count}");
                    counted = true;
                }
                Err(error) => println!("[PROBE] cannot count this boot: {error}"),
            }
        }
        if !hardware_checked {
            match check_hardware() {
                Ok(()) => hardware_checked = true,
                Err(error) => println!("[PROBE] hardware not ready: {error}"),
            }
        }
        // Failures already show up as the hardware or round checks.
        if let Ok(latest) = read_keys(last_key) {
            last_key = latest;
        }
        match round(successes + 1) {
            Ok(summary) => {
                successes += 1;
                println!("[PROBE] ok #{successes}: {summary}");
                if poweroff_after == Some(successes) {
                    println!("[PROBE] Requesting power off");
                    if let Err(error) = std::process::Command::new("/sbin/poweroff").status() {
                        println!("[PROBE] poweroff failed: {error}");
                    }
                }
            }
            Err(error) => println!("[PROBE] waiting: {error}"),
        }
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
