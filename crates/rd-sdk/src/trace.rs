//! Exceptions, as a crash report has them: what kind of error it was, what caused it, and the
//! stack it came up. A panic is reported by itself. An error that was caught and dealt with is
//! reported with [`report`](crate::report).
//!
//! A report may be sent to anyone, so what cannot hold a secret is all that is taken: names of
//! types and functions, files and line numbers, all of which come from the compiled program.
//! An error's message is not taken, as it is put together while running; a panic's is only if
//! written in the source. Nothing the application prints is read.
//!
//! The stack needs the program to keep its names and line numbers: in `Cargo.toml`, under
//! `[profile.release]`, `debug = "line-tables-only"` and `strip = false`.

use std::backtrace::Backtrace;
use std::error::Error;

/// The most causes and frames a report carries.
const CAUSES: usize = 4;
const FRAMES: usize = 16;

/// The name an error's `Debug` starts with, which is that of its type or its variant. Nothing
/// of what follows it, which is the error's data.
fn kind(error: &(dyn Error + 'static)) -> String {
    if let Some(io) = error.downcast_ref::<std::io::Error>() {
        return format!("std::io::Error {:?}", io.kind());
    }
    let shown = format!("{error:?}");
    let end = shown.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let name = &shown[..end.unwrap_or(shown.len())];
    match name.chars().next() {
        Some(first) if first.is_ascii_uppercase() && name.len() <= 40 => name.into(),
        _ => "an error".into(),
    }
}

/// The frames of a backtrace as text, as `function (file:line)`, without those of the standard
/// library and of the runtime around the application, which say nothing of it.
fn frames(backtrace: &str) -> Vec<String> {
    // For a frame that has no file.
    const NAMES: [&str; 7] = [
        "std::",
        "core::",
        "alloc::",
        "__rust",
        "_rust",
        "rust_begin_unwind",
        "_start",
    ];
    // Where a frame that is not the application's comes from.
    const FILES: [&str; 3] = ["/library/", "rd-sdk/src/trace.rs", "rd-sdk/src/runtime/"];
    // Each function, with its file and line if it has them.
    let mut read: Vec<(&str, Option<&str>)> = Vec::new();
    let mut named = false;
    for line in backtrace.lines().map(str::trim) {
        if let Some(at) = line.strip_prefix("at ") {
            if let (true, Some((_, place))) = (named, read.last_mut()) {
                *place = at.rsplit_once(':').map(|(place, _column)| place);
            }
            continue;
        }
        let function = line
            .split_once(": ")
            .filter(|(number, _)| number.parse::<u32>().is_ok());
        named = function.is_some();
        read.extend(function.map(|(_, function)| (function, None)));
    }
    let ours = |&(function, place): &(&str, Option<&str>)| {
        let bare = function.trim_start_matches('<');
        !["<unknown>", "main", "__libc_start_main"].contains(&function)
            && !NAMES.iter().any(|n| bare.starts_with(n))
            // What `rd_ui` runs the application inside.
            && !function.starts_with("keep_running<")
            && !place.is_some_and(|at| FILES.iter().any(|f| at.contains(f)))
    };
    read.into_iter()
        .filter(ours)
        .take(FRAMES)
        .map(|(function, place)| match place {
            Some(place) => {
                let mut last: Vec<&str> = place.rsplit('/').take(3).collect();
                last.reverse();
                format!("{function} ({})", last.join("/"))
            }
            None => function.to_owned(),
        })
        .collect()
}

fn stack() -> Vec<String> {
    frames(&Backtrace::force_capture().to_string())
}

#[cfg(target_os = "linux")]
fn send(note: rd_interfaces::log::Trace) {
    use rd_interfaces::log::{NAME, Note};
    // A report without it is better than an application held up.
    let _ = rd_service::connect(NAME).and_then(|mut log| Ok(log.invoke::<Note>(&note)?));
}

/// Reports an error the application has caught and carries on from, as a crash is reported:
/// its type, what caused it and the stack here.
///
/// ```
/// if let Err(error) = "x".parse::<u32>() {
///     rd_sdk::report(&error);
/// }
/// ```
pub fn report<E: Error + 'static>(error: &E) {
    let causes = std::iter::successors(error.source(), |&cause| cause.source());
    let causes: Vec<String> = causes.take(CAUSES).map(kind).collect();
    // The type as the compiler knows it, which for an enum is not which one it is.
    let named = std::any::type_name::<E>().to_owned();
    let which = kind(error);
    let stack = stack();
    #[cfg(target_os = "linux")]
    send(rd_interfaces::log::Trace::Caught {
        kind: named,
        which,
        causes,
        stack,
    });
    #[cfg(not(target_os = "linux"))]
    let _ = (named, which, causes, stack);
}

/// Has a panic noted before it ends the application.
#[cfg(target_os = "linux")]
pub(crate) fn watch() {
    use rd_interfaces::log::Trace;
    if let Ok(manifest) = std::fs::read_to_string("/app/manifest.toml") {
        let version = manifest.lines().find_map(|line| {
            let value = line.strip_prefix("version")?.trim().strip_prefix('=')?;
            value.trim().parse().ok()
        });
        if let Some(version) = version {
            send(Trace::Version(version));
        }
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if let Some(at) = panic.location() {
            send(Trace::Panic {
                file: at.file().to_owned(),
                line: at.line(),
                column: at.column(),
                // Text written in the source; what was put together while running is not this.
                message: panic
                    .payload()
                    .downcast_ref::<&'static str>()
                    .map(|&said| said.to_owned()),
                stack: stack(),
            });
        }
        before(panic);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_gives_its_name_and_none_of_its_data() {
        #[derive(Debug)]
        #[allow(dead_code)]
        struct Refused(String);
        impl std::fmt::Display for Refused {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
        impl Error for Refused {}
        assert_eq!(kind(&Refused("sk-live-1".into())), "Refused");
        let io = std::io::Error::other("sk-live-1");
        assert_eq!(kind(&io), "std::io::Error Other");
    }

    #[test]
    fn the_stack_is_that_of_the_application() {
        let backtrace = "   0: std::backtrace::Backtrace::create\n             at /rustc/x/library/std/src/backtrace.rs:1:2\n   1: app::account::load\n             at /home/someone/code/app/src/account.rs:41:9\n   2: <app::Bank as rd_sdk::app::App>::update\n             at ./src/main.rs:12:5\n   3: <unknown>\n   4: run<app::Bank>\n             at /src/crates/rd-sdk/src/runtime/mod.rs:149:9\n   5: call_once<fn(), ()>\n             at /rustc/x/library/core/src/ops/function.rs:250:5\n   6: main\n";
        assert_eq!(
            frames(backtrace),
            [
                "app::account::load (app/src/account.rs:41)",
                "<app::Bank as rd_sdk::app::App>::update (./src/main.rs:12)",
            ]
        );
    }
}
