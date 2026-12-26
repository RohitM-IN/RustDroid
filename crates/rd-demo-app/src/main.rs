//! A minimal application: one coloured window that marks where it is clicked. It opens when the
//! launcher asks.
//! Usage: `rd-demo NAME X Y RRGGBB`.

#[cfg(target_os = "linux")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match args.as_slice() {
        [name, x, y, colour] => x
            .parse()
            .ok()
            .zip(y.parse().ok())
            .zip(u32::from_str_radix(colour, 16).ok())
            .map(|((x, y), colour)| (name.clone(), x, y, colour)),
        _ => None,
    };
    let Some((name, x, y, colour)) = parsed else {
        println!("usage: rd-demo NAME X Y RRGGBB");
        std::process::exit(2);
    };
    rd_ui::wait_open(&mut rd_ui::watch_open("demo"));
    loop {
        // Fails while the compositor is away; a new session creates a new window.
        let Err(error) = linux::session(&name, x, y, colour);
        println!("[APP {name}] waiting: {error}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod linux {
    use rd_buffer::Buffer;
    use rd_interfaces::window::{Commit, Create, Event, NAME, NextEvent, Placement};
    use rd_service::{Error, connect};
    use std::convert::Infallible;
    use std::os::fd::AsFd;

    const WIDTH: u32 = 400;
    const HEIGHT: u32 = 300;

    fn commit(buffer: &Buffer, pixels: &[u8], surface: u32) -> Result<(), Error> {
        buffer.write(pixels)?;
        // A new connection each time: an idle one would be closed by the compositor.
        connect(NAME)?.invoke_with_files::<Commit>(&surface, &[buffer.as_fd()])?;
        Ok(())
    }

    /// A small white square marks a click.
    fn mark(pixels: &mut [u8], x: i32, y: i32) {
        for row in y - 4..=y + 4 {
            for column in x - 4..=x + 4 {
                if (0..WIDTH as i32).contains(&column) && (0..HEIGHT as i32).contains(&row) {
                    let at = (row as usize * WIDTH as usize + column as usize) * 4;
                    pixels[at..at + 4].copy_from_slice(&0x00FF_FFFFu32.to_le_bytes());
                }
            }
        }
    }

    pub fn session(name: &str, x: u32, y: u32, colour: u32) -> Result<Infallible, Error> {
        let mut events = connect(NAME)?;
        let surface = events.invoke::<Create>(&Placement {
            x,
            y,
            width: WIDTH,
            height: HEIGHT,
        })?;
        let buffer = Buffer::new(WIDTH, HEIGHT)?;
        let mut pixels = colour.to_le_bytes().repeat((WIDTH * HEIGHT) as usize);
        commit(&buffer, &pixels, surface)?;
        println!("[APP {name}] window ready");

        loop {
            match events.invoke::<NextEvent>(&())? {
                Some(Event::Button {
                    x,
                    y,
                    pressed: true,
                    ..
                }) => {
                    println!("[APP {name}] pressed at {x},{y}");
                    mark(&mut pixels, x, y);
                    commit(&buffer, &pixels, surface)?;
                }
                Some(Event::Key { code, value: 1, .. }) => println!("[APP {name}] key {code}"),
                Some(Event::Focus { focused, .. }) => println!("[APP {name}] focused: {focused}"),
                _ => {}
            }
        }
    }
}
