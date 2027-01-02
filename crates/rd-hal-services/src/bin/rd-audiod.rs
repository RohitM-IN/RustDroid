//! Audio service: plays the sound files it is handed.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal_linux::AlsaAudio;
    use rd_hal_services::{Player, Sound, hardware_error};
    use rd_interfaces::audio::{
        ClearQueue, NAME, Pause, Play, PlayOver, Probe, Queue, Repeat, Seek, SetVolume, Skip,
        Status, Stop,
    };
    use rd_ipc_core::{CallError, Method, dispatch};

    // Every application may play sound, as on a phone. The latest request wins, and one made
    // over what is playing gives it back afterwards.
    let player = Player::new(AlsaAudio);
    rd_service::publish_to_apps(NAME, move |_, request, mut files| match request.method {
        Play::ID => dispatch::<Play>(request, |title| {
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            player.play(&title, file.into()).map_err(hardware_error)
        }),
        PlayOver::ID => dispatch::<PlayOver>(request, |(title, over)| {
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            player
                .play_over(&title, file.into(), over)
                .map_err(hardware_error)
        }),
        Queue::ID => dispatch::<Queue>(request, |(title, after)| {
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            player.queue(&title, file.into(), after);
            Ok(())
        }),
        ClearQueue::ID => dispatch::<ClearQueue>(request, |()| {
            player.clear_queue();
            Ok(())
        }),
        Skip::ID => dispatch::<Skip>(request, |forward| {
            player.skip(forward);
            Ok(())
        }),
        Repeat::ID => dispatch::<Repeat>(request, |repeat| {
            player.repeat(repeat);
            Ok(())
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
        Probe::ID => dispatch::<Probe>(request, |()| {
            let file = files.pop().ok_or(CallError::InvalidArguments)?;
            let sound = Sound::open(file.into()).map_err(hardware_error)?;
            Ok(sound.frames * 1000 / u64::from(sound.rate))
        }),
        _ => dispatch::<Status>(request, |()| Ok(player.status())),
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
