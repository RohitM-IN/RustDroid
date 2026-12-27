//! Audio service: plays the sound files it is handed.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal_linux::AlsaAudio;
    use rd_hal_services::{Player, hardware_error};
    use rd_interfaces::audio::{NAME, Pause, Play, Seek, SetVolume, Status, Stop};
    use rd_ipc_core::{CallError, Method, dispatch};

    // Every application may play sound, as on a phone, and the latest request wins.
    let player = Player::new(AlsaAudio);
    rd_service::publish_to_apps(NAME, move |_, request, mut files| match request.method {
        Play::ID => dispatch::<Play>(request, |title| {
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            player.play(&title, file.into()).map_err(hardware_error)
        }),
        Pause::ID => dispatch::<Pause>(request, |pause| {
            player.pause(pause);
            Ok(())
        }),
        Stop::ID => dispatch::<Stop>(request, |()| {
            player.stop();
            Ok(())
        }),
        Seek::ID => dispatch::<Seek>(request, |ms| {
            player.seek(ms);
            Ok(())
        }),
        SetVolume::ID => dispatch::<SetVolume>(request, |volume| {
            player.set_volume(volume);
            Ok(())
        }),
        _ => dispatch::<Status>(request, |()| Ok(player.status())),
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
