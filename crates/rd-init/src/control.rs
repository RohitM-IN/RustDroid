//! The socket through which the application manager has applications started and stopped.
//! Init takes only an application's ID: what runs, and as whom, comes from what is installed.

use crate::supervisor::Supervisor;
use rd_interfaces::ids;
use rd_interfaces::init::{Running, SOCKET, Start, Stop};
use rd_ipc_core::{CallError, Method, Request, dispatch};
use rd_ipc_local::{Limits, Server};
use rd_platform_api::Platform;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{fs, io, thread};

/// Where installed applications are.
const APPS: &str = "/data/apps";

/// A call waiting for the main loop, which alone starts processes, and where to answer.
pub struct Call {
    request: Request,
    reply: Sender<Result<Vec<u8>, CallError>>,
}

/// Listens in the background. The socket belongs to the application manager.
pub fn listen(platform: &impl Platform) -> io::Result<Receiver<Call>> {
    let path = format!("/run/rd/{SOCKET}");
    let server = Server::bind(&path, 0o600, Limits::default())?;
    platform.grant_device(&path, ids::APPS, 0)?;
    let (calls, received) = channel();
    thread::spawn(move || {
        server.serve(move |peer, request| {
            if ![0, ids::APPS].contains(&peer.uid) {
                return Err(CallError::PermissionDenied);
            }
            let stopped = || CallError::Failed("init is stopping".into());
            let (reply, answer) = channel();
            let request = request.clone();
            calls.send(Call { request, reply }).map_err(|_| stopped())?;
            answer.recv().map_err(|_| stopped())?
        })
    });
    Ok(received)
}

/// An ID names one directory, and nothing outside it.
fn plain(id: &str) -> bool {
    !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._".contains(&b))
}

/// The user and program of an installed application.
fn installed(id: &str) -> Option<(u32, String)> {
    if !plain(id) {
        return None;
    }
    let record = fs::read_to_string(format!("{APPS}/{id}/record")).ok()?;
    let uid: u32 = record.split_once(' ')?.0.parse().ok()?;
    // Never a system user, whatever the record says.
    (uid >= ids::FIRST_INSTALLED).then(|| (uid, format!("{APPS}/{id}/app")))
}

pub fn handle(supervisor: &mut Supervisor<impl Platform>, call: Call) {
    let failed = |e: io::Error| CallError::Failed(e.to_string());
    let request = &call.request;
    let result = match request.method {
        Start::ID => dispatch::<Start>(request, |id| {
            let (uid, program) =
                installed(&id).ok_or_else(|| CallError::Failed("not installed".into()))?;
            supervisor.start_app(&id, uid, program).map_err(failed)?;
            Ok(uid)
        }),
        Stop::ID => dispatch::<Stop>(request, |id| supervisor.stop_app(&id).map_err(failed)),
        _ => dispatch::<Running>(request, |()| Ok(supervisor.running_apps())),
    };
    // The caller may have given up.
    let _ = call.reply.send(result);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_cannot_leave_the_applications_directory() {
        assert!(plain("com.example.a_1"));
        for bad in ["..", ".staging", "a/b", "A"] {
            assert!(!plain(bad), "{bad}");
        }
    }
}
