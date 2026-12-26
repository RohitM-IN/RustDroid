//! Counts taps, and can say how much room is left.

use rd_sdk::{Access, App, Device, Permission, Rect, Screen};

const ADD: Rect = Rect::new(68, 560, 584, 120);
const RESET: Rect = Rect::new(68, 700, 584, 88);
const ROOM: Rect = Rect::new(68, 1100, 584, 88);

#[derive(Clone, PartialEq, Default)]
struct Tally {
    count: u32,
    /// Unset until the user first wants to know.
    access: Option<Access>,
    free_mib: Option<u64>,
}

impl App for Tally {
    fn draw(&self, screen: &mut Screen) {
        screen.title("Tally");
        screen.card(Rect::new(36, 180, 648, 660));
        screen.centred(&self.count.to_string(), 240, 220.0);
        screen.button(ADD, "Add one");
        screen.button(RESET, "Start again");

        screen.card(Rect::new(36, 900, 648, 320));
        let room = match (self.access, self.free_mib) {
            (None | Some(Access::NotAsked), _) => "Room left: not shown".to_owned(),
            (Some(Access::Asking), _) => "Waiting for your answer".to_owned(),
            (Some(Access::Granted), Some(free)) => format!("Room left: {free} MB"),
            _ => "Room left: not allowed".to_owned(),
        };
        screen.centred(&room, 980, 36.0);
        screen.button(ROOM, "How much room is left?");
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        if ADD.contains(x, y) {
            self.count += 1;
            println!("[TALLY] count {}", self.count);
        } else if RESET.contains(x, y) {
            self.count = 0;
            println!("[TALLY] count 0");
        } else if ROOM.contains(x, y) {
            self.access = Some(device.ask(Permission::StorageInfo));
        }
    }

    fn update(&mut self, device: &mut Device) {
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
    rd_sdk::run(Tally::default())
}
