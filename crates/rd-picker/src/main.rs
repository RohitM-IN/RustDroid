//! The file picker: a screen over the application that asked, where the user chooses one file,
//! or a place for one. It alone sees the shared files; the application is given a copy, or has
//! its own copied, and nothing else.

#[cfg(target_os = "linux")]
mod folders;
#[cfg(target_os = "linux")]
mod request;
#[cfg(target_os = "linux")]
mod screen;

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::sync::Arc;
    let requests = Arc::new(request::Requests::default());
    let shown = Arc::clone(&requests);
    std::thread::spawn(move || rd_ui::keep_running("PICKER", || screen::session(&shown)));
    request::serve(requests)
}

#[cfg(not(target_os = "linux"))]
fn main() {}
