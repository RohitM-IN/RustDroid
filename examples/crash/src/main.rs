//! Catches one error and then gives up on another, holding a secret all the while, so that what
//! its reports say and leave out can be seen. The developer tool's boot test installs it.

use rd_sdk::{App, Device, Screen};
use std::fmt;
use std::time::Duration;

/// An error with a cause, and with data that must not reach a report.
#[derive(Debug)]
struct Refused {
    token: String,
    cause: std::io::Error,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the server refused {}", self.token)
    }
}

impl std::error::Error for Refused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// Stands for a token got from a server.
fn token() -> String {
    String::from("sk-live-") + "9f8e7d6c5b4a"
}

#[inline(never)]
fn send_request() -> Result<(), Refused> {
    Err(Refused {
        token: token(),
        cause: std::io::Error::new(std::io::ErrorKind::TimedOut, token()),
    })
}

#[inline(never)]
fn load_account() {
    println!("signed in with {}", token());
    if let Err(error) = send_request() {
        rd_sdk::report(&error);
        panic!("cannot go on: {error}");
    }
}

#[derive(Clone, PartialEq, Default)]
struct Crash;

impl App for Crash {
    fn draw(&self, screen: &mut Screen) {
        screen.title("Crash");
    }

    fn update(&mut self, _: &mut Device) {
        load_account();
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }
}

fn main() {
    rd_sdk::run(Crash)
}
