//! Starts one installed application with as little as it can work with. Init runs this as root:
//! `rd-sandbox ID UID`. It builds the application's view of the system, becomes its user, limits
//! what it may ask of the kernel, and then becomes the application.
//!
//! The application sees its own directory at `/app`, the system fonts, the service sockets,
//! `/dev/null` and, at `/data`, a directory of its own to write to. One whose manifest says
//! `shared_files` also has `/shared`, and `/sdcard` if there is a card. Files alone sees the
//! system's `/etc` and `/usr`, read only, under `/system`. Nothing else exists for it, and it has no network.

#[cfg(target_os = "linux")]
mod filter;

#[cfg(target_os = "linux")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let error = match args.as_slice() {
        [id, uid] => match uid.parse() {
            Ok(uid) => confine::run(id, uid),
            Err(_) => "not a user ID".into(),
        },
        _ => "usage: rd-sandbox ID UID".into(),
    };
    println!("[SANDBOX] {error}");
    std::process::exit(1);
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod confine;
