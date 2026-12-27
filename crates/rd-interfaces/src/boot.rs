//! What the system tells the host that started it, over a virtio serial port: one line of JSON
//! for each event.

/// The name of the port.
pub const PORT: &str = "org.rustdroid.control";
/// Where init puts the port: its own name in `/dev` depends on what else the machine has.
pub const DEVICE: &str = "/dev/rd-control";

pub const STARTED: &str = r#"{"protocol":1,"event":"boot_started"}"#;
/// Everything has started and stayed up. A new system is kept only after this.
pub const SUCCESS: &str = r#"{"protocol":1,"event":"boot_success"}"#;
/// Not everything came up in time.
pub const FAILED: &str = r#"{"protocol":1,"event":"boot_failed","reason":"service_timeout"}"#;
