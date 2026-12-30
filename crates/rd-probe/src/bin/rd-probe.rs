//! Exercises every system service in a loop. The boot tests read its output.

#[cfg(target_os = "linux")]
fn main() {
    use rd_interfaces::log::{Kind, Level, Read};
    use rd_interfaces::{audio, config, events, hello, network, packages, storage, window};
    use rd_service::{Error, connect, log};
    use std::fs::File;
    use std::os::fd::AsFd;
    use std::{thread, time::Duration};

    // `--poweroff-after N` asks for shutdown after N successful rounds.
    let args: Vec<String> = std::env::args().collect();
    let poweroff_after: Option<u64> = args
        .windows(2)
        .find(|pair| pair[0] == "--poweroff-after")
        .and_then(|pair| pair[1].parse().ok());
    // `--install-test` puts an application on the device for the screen test to open and remove.
    let mut install_due = args.iter().any(|a| a == "--install-test");
    // `--check-packages` installs, updates and removes packages; it needs root.
    let mut packages_due = args.iter().any(|a| a == "--check-packages");

    // `--play FILE` plays it, pausing once, and powers off when it has been heard.
    let sound = args
        .windows(2)
        .find(|pair| pair[0] == "--play")
        .map(|pair| pair[1].clone());

    fn play(path: &str) -> Result<(), Error> {
        let file = File::open(path)?;
        let mut player = connect(audio::NAME)?;
        player.invoke_with_files::<audio::Play>(&"tone".into(), &[file.as_fd()])?;
        thread::sleep(Duration::from_millis(700));
        player.invoke::<audio::Pause>(&true)?;
        let paused = player.invoke::<audio::Status>(&())?.position_ms;
        thread::sleep(Duration::from_millis(500));
        let held = player.invoke::<audio::Status>(&())?;
        player.invoke::<audio::Pause>(&false)?;
        let mut now = held.clone();
        for _ in 0..100 {
            thread::sleep(Duration::from_millis(100));
            now = player.invoke::<audio::Status>(&())?;
            if !now.playing {
                break;
            }
        }
        println!(
            "[PROBE] audio: paused {}, finished {}, at {} of {} ms",
            !held.playing && held.position_ms == paused && paused > 0,
            !now.playing,
            now.position_ms,
            now.duration_ms
        );
        // Played again, with the same sound rung over it part way.
        player.invoke_with_files::<audio::Play>(&"tone".into(), &[file.as_fd()])?;
        thread::sleep(Duration::from_millis(700));
        let again = File::open(path)?;
        let bell = ("bell".to_owned(), audio::Over::Pause);
        player.invoke_with_files::<audio::PlayOver>(&bell, &[again.as_fd()])?;
        let rang = player.invoke::<audio::Status>(&())?.title == "bell";
        let mut resumed = false;
        for _ in 0..100 {
            thread::sleep(Duration::from_millis(100));
            now = player.invoke::<audio::Status>(&())?;
            resumed |= now.title == "tone" && now.playing;
            if now.title == "tone" && !now.playing {
                break;
            }
        }
        println!("[PROBE] audio focus: rang {rang}, resumed {resumed}");
        Ok(())
    }

    fn power_off() {
        println!("[PROBE] Requesting power off");
        if let Err(error) = std::process::Command::new("/sbin/poweroff").status() {
            println!("[PROBE] poweroff failed: {error}");
        }
    }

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
        log(Level::Info, &format!("boot {count} counted"));
        if count > 1 {
            let kept = logged(&format!("boot {} counted", count - 1))?;
            println!("[PROBE] log of the boot before kept: {kept}");
        }
        Ok(count)
    }

    /// Whether the log service still has a record saying `message`.
    fn logged(message: &str) -> Result<bool, Error> {
        let mut records = connect(rd_interfaces::log::NAME)?;
        let mut before = None;
        loop {
            let page = records.invoke::<Read>(&(Kind::Log, before))?;
            let Some(oldest) = page.last() else {
                return Ok(false);
            };
            if page.iter().any(|record| record.message == message) {
                return Ok(true);
            }
            before = Some(oldest.sequence);
        }
    }

    fn install_test() -> Result<(), Error> {
        let package = File::open("/usr/share/rustdroid/test-packages/v1.rdpkg")?;
        let fd = [package.as_fd()];
        connect(packages::NAME)?.invoke_with_files::<packages::Install>(&(), &fd)?;
        println!("[PROBE] installed the test app");
        Ok(())
    }

    /// Installs on the first boot. On the second, finds it still there, updates it, tries what
    /// must be refused and removes it.
    fn check_packages() -> Result<(), Error> {
        let file = |name: &str| File::open(format!("/usr/share/rustdroid/test-packages/{name}"));
        let mut client = connect(packages::NAME)?;
        let install = |name: &str| -> Result<packages::Installed, Error> {
            let package = file(name)?;
            let fd = [package.as_fd()];
            Ok(connect(packages::NAME)?.invoke_with_files::<packages::Install>(&(), &fd)?)
        };
        let found = client.invoke::<packages::List>(&())?;
        let test = |a: &&packages::Installed| a.id == "org.example.test";
        let Some(old) = found.iter().find(test) else {
            let new = install("v1.rdpkg")?;
            println!(
                "[PROBE] packages: installed version {} as uid {}",
                new.version, new.uid
            );
            return Ok(());
        };
        println!(
            "[PROBE] packages: kept version {} as uid {}",
            old.version, old.uid
        );
        let new = install("v2.rdpkg")?;
        let downgrade = install("v1.rdpkg").is_err();
        let stranger = install("stranger.rdpkg").is_err();
        client.invoke::<packages::Remove>(&new.id)?;
        let left = client.invoke::<packages::List>(&())?;
        let left = left.iter().filter(test).count();
        println!(
            "[PROBE] packages: updated to {}, downgrade refused {downgrade}, stranger refused {stranger}, {left} left",
            new.version
        );
        Ok(())
    }

    /// Exercises each hardware service once.
    fn check_hardware() -> Result<(), Error> {
        let (width, height) = connect(window::NAME)?.invoke::<window::Info>(&())?;
        println!("[PROBE] screen {width}x{height}");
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

    let mut hardware_checked = false;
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
        if install_due && successes > 0 {
            match install_test() {
                Ok(()) => install_due = false,
                Err(error) => println!("[PROBE] cannot install the test app: {error}"),
            }
        }
        if packages_due && successes > 0 {
            match check_packages() {
                Ok(()) => packages_due = false,
                Err(error) => println!("[PROBE] packages failed: {error}"),
            }
        }
        match round(successes + 1) {
            Ok(summary) => {
                successes += 1;
                println!("[PROBE] ok #{successes}: {summary}");
                if poweroff_after == Some(successes) {
                    power_off();
                }
                // After a few rounds, so that everything has started.
                if successes == 3
                    && let Some(path) = &sound
                {
                    if let Err(error) = play(path) {
                        println!("[PROBE] audio failed: {error}");
                    }
                    power_off();
                }
            }
            Err(error) => println!("[PROBE] waiting: {error}"),
        }
        thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
