//! Applications run on RustDroid. This lets them be checked on other systems.

use crate::{Access, App, Chosen, Indexed, Media, MediaKind, Permission, Thumbnail};

pub struct Device;

impl Device {
    pub fn copy(&mut self, _text: &str) -> bool {
        false
    }

    pub fn share(&mut self, _text: &str) {}

    pub fn open_with(&mut self, _path: &str) {}

    pub fn opened(&mut self) -> Option<std::path::PathBuf> {
        None
    }

    pub fn received_text(&mut self) -> Option<String> {
        None
    }

    pub fn pick(&mut self, _endings: &[&str]) -> bool {
        false
    }

    pub fn save_to(&mut self, _name: &str, _contents: &[u8]) -> bool {
        false
    }

    pub fn chosen(&mut self) -> Option<Chosen> {
        None
    }

    pub fn notify_with(&mut self, _: u32, _: &str, _: &str, _: &[&str]) -> bool {
        false
    }

    pub fn pressed_actions(&mut self) -> Vec<(u32, usize)> {
        Vec::new()
    }

    pub fn notify(&mut self, _id: u32, _title: &str, _text: &str) -> bool {
        false
    }

    pub fn cancel_notification(&mut self, _id: u32) -> bool {
        false
    }

    pub fn access(&mut self, _permission: Permission) -> Access {
        Access::Refused
    }

    pub fn ask(&mut self, _permission: Permission) -> Access {
        Access::Refused
    }

    pub fn files_version(&mut self) -> Option<u64> {
        None
    }

    pub fn files(&mut self) -> Option<(u64, Vec<Indexed>)> {
        None
    }

    pub fn media_version(&mut self) -> Option<u64> {
        None
    }

    pub fn media(&mut self, _kind: MediaKind) -> Option<(u64, Vec<Media>)> {
        None
    }

    pub fn thumbnail(&mut self, _path: &str) -> Thumbnail {
        Thumbnail::Unknown
    }

    pub fn free_storage(&mut self) -> Option<u64> {
        None
    }

    pub fn volumes(&mut self) -> Option<Vec<(String, u64)>> {
        None
    }

    pub fn networks(&mut self) -> Option<Vec<(String, bool)>> {
        None
    }

    pub fn download(&mut self, _url: &str, _name: &str) -> Option<u32> {
        None
    }

    pub fn downloads(&mut self) -> Option<Vec<crate::Download>> {
        None
    }

    pub fn cancel_download(&mut self, _id: u32) -> bool {
        false
    }

    pub fn proxy(&mut self) -> Option<crate::Proxy> {
        None
    }

    pub fn online(&mut self) -> Option<bool> {
        None
    }

    pub fn system(&mut self) -> crate::System {
        crate::System::default()
    }

    pub fn set_alarm(&mut self, _id: u32, _at: std::time::SystemTime) -> bool {
        false
    }

    pub fn schedule(&mut self, _work: crate::Work) -> bool {
        false
    }

    pub fn cancel_work(&mut self, _id: u32) -> bool {
        false
    }

    pub fn cancel_alarm(&mut self, _id: u32) -> bool {
        false
    }

    pub fn alarms(&mut self) -> Option<Vec<(u32, std::time::SystemTime)>> {
        None
    }

    pub fn show_over_lock(&mut self, _on: bool) -> bool {
        false
    }

    pub fn fired_alarms(&mut self) -> Vec<u32> {
        Vec::new()
    }

    pub fn play(&mut self, _path: &std::path::Path, _title: &str) -> bool {
        false
    }

    pub fn ring(&mut self, _path: &std::path::Path, _title: &str) -> bool {
        false
    }

    pub fn chime(&mut self, _path: &std::path::Path, _title: &str) -> bool {
        false
    }

    pub fn pause(&mut self, _pause: bool) {}

    pub fn seek(&mut self, _ms: u64) {}

    pub fn set_volume(&mut self, _volume: u8) {}

    pub fn queue(&mut self, _: &std::path::Path, _: &str, _: bool) -> bool {
        false
    }

    pub fn clear_queue(&mut self) {}

    pub fn repeat(&mut self, _: bool) {}

    pub fn playback(&mut self) -> Option<crate::Playback> {
        None
    }

    pub fn storage(&self) -> crate::Storage {
        crate::Storage::at("data")
    }

    pub fn shared(&self) -> Option<crate::Storage> {
        None
    }
}

pub fn run(_app: impl App) -> ! {
    eprintln!("This application runs on RustDroid.");
    std::process::exit(1)
}
