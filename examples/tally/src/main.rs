//! Counts taps, can say how much room is left, and shows the first shared picture.

use rd_sdk::{
    Access, App, Device, MediaKind, Permission, Picture, Rect, Screen, Work, rect, sized, sizedf,
};
use std::net::UdpSocket;
use std::rc::Rc;
use std::time::Duration;

fn add() -> Rect {
    rect(68, 560, 584, 120)
}
fn reset() -> Rect {
    rect(68, 700, 284, 88)
}
fn later() -> Rect {
    rect(368, 700, 284, 88)
}
fn room_button() -> Rect {
    rect(68, 1100, 584, 88)
}

fn picture_button() -> Rect {
    rect(68, 1240, 584, 120)
}

#[derive(Clone, PartialEq, Default)]
struct Tally {
    count: u32,
    /// Unset until the user first wants to know.
    access: Option<Access>,
    free_mib: Option<u64>,
    /// Set once the user has asked to see a picture: the version of the library last looked at.
    looked: Option<Option<u64>>,
    picture: Option<Rc<Picture>>,
}

impl Tally {
    /// Looks for a picture to show, if asked to and the library has changed since last time.
    fn look(&mut self, device: &mut Device) {
        let Some(looked) = self.looked else {
            return;
        };
        let version = device.media_version();
        if version.is_none() || version == looked {
            return;
        }
        self.looked = Some(version);
        let Some((_, pictures)) = device.media(MediaKind::Picture) else {
            return;
        };
        let small = pictures
            .first()
            .and_then(|p| device.thumbnail(&p.path).picture());
        println!(
            "[TALLY] pictures {}, thumbnail {}",
            pictures.len(),
            small.is_some()
        );
        self.picture = small.map(Rc::new);
    }
}

impl App for Tally {
    fn draw(&self, screen: &mut Screen) {
        screen.title("Tally");
        screen.card(rect(36, 180, 648, 660));
        screen.centred(&self.count.to_string(), sized(240), sizedf(220.0));
        screen.button(add(), "Add one");
        screen.button(reset(), "Start again");
        screen.button(later(), "One later");

        screen.card(rect(36, 900, 648, 320));
        let room = match (self.access, self.free_mib) {
            (None | Some(Access::NotAsked), _) => "Room left: not shown".to_owned(),
            (Some(Access::Asking), _) => "Waiting for your answer".to_owned(),
            (Some(Access::Granted), Some(free)) => format!("Room left: {free} MB"),
            _ => "Room left: not allowed".to_owned(),
        };
        screen.centred(&room, sized(980), sizedf(36.0));
        screen.button(room_button(), "How much room is left?");
        match &self.picture {
            Some(picture) => picture.draw(screen.canvas, picture_button()),
            None => screen.button(picture_button(), "Show a shared picture"),
        }
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        if add().contains(x, y) {
            self.count += 1;
            println!("[TALLY] count {}", self.count);
        } else if reset().contains(x, y) {
            self.count = 0;
            println!("[TALLY] count 0");
        } else if later().contains(x, y) {
            // Long enough for the system to have stopped the application first, in its test.
            let work = Work::new(1).after(Duration::from_secs(40));
            println!("[TALLY] left work {}", device.schedule(work));
        } else if room_button().contains(x, y) {
            self.access = Some(device.ask(Permission::StorageInfo));
        } else if picture_button().contains(x, y) {
            self.looked = Some(None);
        }
    }

    fn work(&mut self, id: u32, device: &mut Device) -> bool {
        println!("[TALLY] work {id}");
        device.notify(1, "Tally", "Done while you were away")
    }

    fn update(&mut self, device: &mut Device) {
        self.look(device);
        if self.access.is_none() {
            return;
        }
        let access = device.access(Permission::StorageInfo);
        self.access = Some(access);
        let free = (access == Access::Granted)
            .then(|| device.free_storage())
            .flatten()
            .map(|bytes| bytes >> 20);
        if free != self.free_mib {
            if let Some(free) = free {
                println!("[TALLY] room {free} MB");
            }
            self.free_mib = free;
        }
    }
}

fn main() {
    println!("[TALLY] opened");
    // Whether there is a way out: looks for a route to the gateway of QEMU's network, and sends nothing.
    let route = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("10.0.2.2:9"));
    match route {
        Ok(()) => println!("[TALLY] network true"),
        Err(error) => println!("[TALLY] network false: {}", error.kind()),
    }
    rd_sdk::run(Tally::default())
}
