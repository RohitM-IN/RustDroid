//! Device info: an application that needs both permissions. It asks when the user first wants
//! the figures, and copes with being told no, or with that changing later.

use rd_sdk::{Access, App, Device, Permission, Rect, Screen, System};

/// What each card is about, and where it begins.
const CARDS: [(Permission, &str, u32); 2] = [
    (Permission::NetworkState, "Network", 180),
    (Permission::StorageInfo, "Storage", 580),
];
/// The most lines a card has room for.
const LINES: usize = 3;

const fn button(top: u32) -> Rect {
    Rect::new(68, top + 240, 584, 88)
}

/// What one card says.
#[derive(Clone, PartialEq, Default)]
enum Shown {
    #[default]
    NotAsked,
    Asking,
    /// And whether asking again would do nothing.
    Refused(bool),
    Figures(Vec<String>),
}

#[derive(Clone, PartialEq, Default)]
struct Info {
    cards: [Shown; 2],
    /// The cards whose figures the user has asked to see.
    wanted: [bool; 2],
    /// What needs no permission.
    device: Vec<String>,
}

fn about(system: &System) -> Vec<String> {
    let minutes = system.uptime.as_secs() / 60;
    let memory = format!(
        "Memory: {} MB free of {} MB",
        system.memory_free >> 20,
        system.memory_total >> 20
    );
    vec![
        system.os.clone(),
        format!("Linux {}", system.kernel),
        format!("Processor: {} × {}", system.processors, system.arch),
        memory,
        format!("On for {} h {} min", minutes / 60, minutes % 60),
    ]
}

fn figures(permission: Permission, device: &mut Device) -> Vec<String> {
    let lines: Option<Vec<String>> = match permission {
        Permission::NetworkState => device.networks().map(|found| {
            let state = |up| if up { "connected" } else { "off" };
            found
                .into_iter()
                .map(|(name, up)| format!("{name}: {}", state(up)))
                .collect()
        }),
        Permission::StorageInfo => device.volumes().map(|found| {
            found
                .into_iter()
                .map(|(at, free)| format!("{at}: {} MB free", free >> 20))
                .collect()
        }),
    };
    let mut lines = lines.unwrap_or_else(|| vec!["Not available".to_owned()]);
    lines.truncate(LINES);
    lines
}

impl Info {
    /// Puts what was found on a card, and logs it if it is news or was asked for.
    fn set(&mut self, card: usize, access: Access, asked: bool, device: &mut Device) {
        let (permission, title, _) = CARDS[card];
        let now = match access {
            Access::Granted => Shown::Figures(figures(permission, device)),
            Access::Asking => Shown::Asking,
            Access::NotAsked => Shown::NotAsked,
            // Asked, and refused without a question: the user will not be asked again.
            Access::Refused if asked => Shown::Refused(true),
            // Looking again does not change what is known about asking.
            Access::Refused => match self.cards[card] {
                Shown::Refused(blocked) => Shown::Refused(blocked),
                _ => Shown::Refused(false),
            },
        };
        if now != self.cards[card] || asked {
            let title = title.to_lowercase();
            match now {
                Shown::Figures(_) => println!("[INFO] {title}: granted"),
                Shown::Refused(true) => println!("[INFO] {title}: blocked"),
                Shown::Refused(false) => println!("[INFO] {title}: denied"),
                Shown::NotAsked => println!("[INFO] {title}: not allowed now"),
                Shown::Asking => {}
            }
        }
        self.cards[card] = now;
    }
}

impl App for Info {
    fn draw(&self, screen: &mut Screen) {
        screen.title("Device info");
        for ((_, title, top), shown) in CARDS.into_iter().zip(&self.cards) {
            screen.card(Rect::new(36, top, 648, 360));
            let theme = screen.theme;
            let fonts = screen.fonts;
            screen
                .canvas
                .text(&fonts.semibold, title, 68, top + 32, 32.0, theme.accent);
            let lines = match shown {
                Shown::NotAsked => vec!["Not shown yet".to_owned()],
                Shown::Asking => vec!["Waiting for your answer".to_owned()],
                Shown::Refused(blocked) => vec![
                    "Not allowed".to_owned(),
                    if *blocked {
                        "You can change this in Settings.".to_owned()
                    } else {
                        "Tap below to be asked again.".to_owned()
                    },
                ],
                Shown::Figures(lines) => lines.clone(),
            };
            for (at, line) in (top + 92..).step_by(44).zip(&lines) {
                screen
                    .canvas
                    .text(&fonts.regular, line, 68, at, 28.0, theme.text);
            }
            screen.button(button(top), &format!("Show {}", title.to_lowercase()));
        }
        screen.card(Rect::new(36, 980, 648, 340));
        let theme = screen.theme;
        let fonts = screen.fonts;
        screen
            .canvas
            .text(&fonts.semibold, "This device", 68, 1012, 32.0, theme.accent);
        for (at, line) in (1072..).step_by(44).zip(&self.device) {
            screen
                .canvas
                .text(&fonts.regular, line, 68, at, 28.0, theme.text);
        }
    }

    fn start(&mut self, device: &mut Device) {
        self.device = about(&device.system());
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        for (card, (permission, _, top)) in CARDS.into_iter().enumerate() {
            if button(top).contains(x, y) {
                self.wanted[card] = true;
                let access = device.ask(permission);
                self.set(card, access, true, device);
            }
        }
    }

    /// Permissions can be answered, expire or be changed in Settings at any time.
    fn update(&mut self, device: &mut Device) {
        self.device = about(&device.system());
        for (card, (permission, _, _)) in CARDS.into_iter().enumerate() {
            if self.wanted[card] {
                let access = device.access(permission);
                self.set(card, access, false, device);
            }
        }
    }
}

fn main() {
    println!("[INFO] opened");
    rd_sdk::run(Info::default())
}
