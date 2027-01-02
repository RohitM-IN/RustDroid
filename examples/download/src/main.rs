//! Fetches two files into the `Download` folder: one whose server drops the connection part of
//! the way, and one that takes long enough to be stopped. The download boot test drives it.

use rd_sdk::{App, Device, DownloadState, Rect, Screen, rect, sized, sizedf};
use std::time::Duration;

const SERVER: &str = "http://10.0.2.2:8089";

fn dropped() -> Rect {
    rect(68, 400, 584, 120)
}
fn slow() -> Rect {
    rect(68, 560, 584, 120)
}

#[derive(Clone, PartialEq, Default)]
struct Fetcher {
    lines: Vec<String>,
}

impl App for Fetcher {
    fn draw(&self, screen: &mut Screen) {
        screen.title("Download");
        screen.button(dropped(), "Download a file");
        screen.button(slow(), "Download a slow one");
        for (at, line) in (0..).zip(&self.lines) {
            screen.centred(line, sized(800 + at * 60), sizedf(32.0));
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        let file = if dropped().contains(x, y) {
            "dropped.bin"
        } else if slow().contains(x, y) {
            "slow.bin"
        } else {
            return;
        };
        let taken = device.download(&format!("{SERVER}/{file}"), "");
        println!("[FETCHER] {file} taken {}", taken.is_some());
    }

    fn update(&mut self, device: &mut Device) {
        let all = device.downloads().unwrap_or_default();
        let lines: Vec<String> = all
            .iter()
            .map(|d| match &d.state {
                DownloadState::Done => format!("{}: done", d.name),
                DownloadState::Failed(why) => format!("{}: {why}", d.name),
                DownloadState::Running | DownloadState::Waiting => {
                    format!("{}: {} bytes", d.name, d.done)
                }
            })
            .collect();
        self.lines = lines;
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }
}

fn main() {
    println!("[FETCHER] opened");
    rd_sdk::run(Fetcher::default())
}
