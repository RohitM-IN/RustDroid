# rd-alsa

Plays sound through the Linux kernel's ALSA interface, without `libasound`.

It does what the system needs and no more: a playback device taking interleaved signed 16-bit
samples. Sound data goes through an ordinary `write`; the device is set up and controlled with
four `ioctl` calls.

This is the only crate in the workspace with `unsafe` code, all of it in `src/sys.rs`. The layout
and numbers there are those of `include/uapi/sound/asound.h`, and the tests check them.

| File | Contents |
|---|---|
| `src/lib.rs` | `Pcm`: the safe interface |
| `src/sys.rs` | The kernel's structure and calls |
