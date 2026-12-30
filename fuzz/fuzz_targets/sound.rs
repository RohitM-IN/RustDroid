//! What the media service does with a sound file, using its own code.

#![no_main]

#[allow(dead_code)]
#[path = "../../crates/rd-mediad/src/library.rs"]
mod library;
#[allow(dead_code)]
#[path = "../../crates/rd-mediad/src/read.rs"]
mod read;

use libfuzzer_sys::fuzz_target;
use rd_interfaces::media::Kind;
use std::fs::{self, File};

fuzz_target!(|bytes: &[u8]| {
    let path = std::env::temp_dir().join(format!("rd-fuzz-{}", std::process::id()));
    fs::write(&path, bytes).unwrap();
    read::details(File::open(&path).unwrap(), Kind::Sound);
    read::thumbnail(File::open(&path).unwrap(), Kind::Sound);
});
