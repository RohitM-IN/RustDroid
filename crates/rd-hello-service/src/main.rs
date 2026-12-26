//! First independent RustDroid system service: prints a heartbeat.

use rd_common::{OS_NAME, OS_VERSION};
use std::thread;
use std::time::Duration;

const HEARTBEAT: Duration = Duration::from_secs(5);

/// Parses `--exit-after N`, used to exercise supervision.
fn exit_after(args: &[String]) -> Option<u64> {
    args.windows(2)
        .find(|pair| pair[0] == "--exit-after")
        .and_then(|pair| pair[1].parse().ok())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let limit = exit_after(&args);

    println!("[SERVICE] {OS_NAME} system service started");
    println!("[SERVICE] OS version: {OS_VERSION}");

    for beat in 1u64.. {
        println!("[SERVICE] Heartbeat #{beat}");
        if limit.is_some_and(|limit| beat >= limit) {
            println!("[SERVICE] Exiting intentionally for testing");
            return;
        }
        thread::sleep(HEARTBEAT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<u64> {
        exit_after(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn exit_after_is_optional_and_validated() {
        assert_eq!(parse(&["svc"]), None);
        assert_eq!(parse(&["svc", "--exit-after", "2"]), Some(2));
        assert_eq!(parse(&["svc", "--exit-after", "x"]), None);
        assert_eq!(parse(&["svc", "--exit-after"]), None);
    }
}
