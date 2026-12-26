//! Display service.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_buffer::Buffer;
    use rd_hal::{DisplayHal, Image};
    use rd_hal_linux::Kms;
    use rd_hal_services::hardware_error;
    use rd_interfaces::display::{Fill, Info, NAME, Show};
    use rd_ipc_core::{CallError, Method, dispatch};
    use rd_system_services::require_system;
    use std::sync::Arc;

    // Failing exits, and init grants the device again before the next attempt.
    let screen = Arc::new(Kms::open(Kms::DEVICE)?);
    // Until there is a compositor, the pointer is drawn here.
    let pointer_screen = Arc::clone(&screen);
    std::thread::spawn(move || follow_pointer(pointer_screen.as_ref()));
    let own_uid = nix::unistd::getuid().as_raw();
    rd_service::publish_with_files(NAME, move |peer, request, mut files| match request.method {
        Fill::ID => dispatch::<Fill>(request, |rgb| {
            require_system(peer.uid, own_uid)?;
            screen.fill(rgb).map_err(hardware_error)
        }),
        Show::ID => dispatch::<Show>(request, |at| {
            require_system(peer.uid, own_uid)?;
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            let pixels = Buffer::from_fd(file, at.width, at.height)
                .and_then(|buffer| buffer.read())
                .map_err(|_| CallError::InvalidArguments)?;
            screen
                .show(Image {
                    x: at.x,
                    y: at.y,
                    width: at.width,
                    height: at.height,
                    pixels,
                })
                .map_err(hardware_error)
        }),
        _ => dispatch::<Info>(request, |()| screen.info().map_err(hardware_error)),
    })
}

#[cfg(target_os = "linux")]
fn follow_pointer(screen: &impl rd_hal::DisplayHal) -> ! {
    loop {
        // Only an error ends a session, for example when the input service restarts.
        let Err(e) = pointer_session(screen);
        println!("[DISPLAY] waiting for input: {e}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(target_os = "linux")]
fn pointer_session(
    screen: &impl rd_hal::DisplayHal,
) -> Result<std::convert::Infallible, rd_service::Error> {
    use rd_interfaces::input::{AwaitPointer, NAME};

    let mut input = rd_service::connect(NAME)?;
    // Sequence numbers start again when the input service does.
    let mut seen = 0;
    loop {
        if let Some(pointer) = input.invoke::<AwaitPointer>(&seen)? {
            seen = pointer.sequence;
            if let Err(e) = screen.move_pointer(pointer.x, pointer.y) {
                println!("[DISPLAY] cannot draw the pointer: {e}");
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
