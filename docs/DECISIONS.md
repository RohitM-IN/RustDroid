# Decisions

| # | Decision | Reason |
|---|---|---|
| 1 | Linux kernel first; no custom kernel | Drivers, power management and hardware support |
| 2 | Independent OS, not an AOSP fork | Keeps control of the architecture |
| 3 | Buildroot for kernel and initramfs | Reproducible QEMU images without hand-configuring Linux |
| 4 | Static musl userspace | No dependency on a target C library |
| 5 | Docker as the build environment, replacing native WSL2 setup | Pinned, reproducible, shared with CI |
| 6 | `rd-init` mounts `/dev`, `/proc`, `/sys` itself | Booting with `rdinit=` skips Buildroot's mount script |
| 7 | `rd-init` reaps orphaned processes from the start | PID 1 inherits them; otherwise zombies accumulate |
| 8 | `unsafe` is forbidden workspace-wide (but see 27); `nix` provides system calls | Revisit only with a documented safety argument |
| 9 | Rust linker default instead of `musl-gcc` | No C dependencies; avoids linker mismatch with static-PIE |
| 10 | No default Cargo build target | Keeps `cargo test` usable on any host; scripts pass `--target` |
| 11 | Add crates only when they have code | Avoids dozens of empty placeholders |
| 12 | IPC uses serde with postcard, not Protobuf | All peers are Rust; less tooling. A non-Rust client would need another format |
| 13 | Plain threads, not Tokio | Simpler and enough for a few services |
| 14 | Events are polled, not pushed | Fits request/response IPC; revisit when a subscriber needs low latency |
| 15 | Service manager checks liveness on lookup | No long-lived connections or death notifications needed yet |
| 16 | `signal-hook` for init's signals | Safe API; keeps `unsafe` forbidden |
| 17 | One user per service; init hands each its device nodes | Least privilege without supplementary groups |
| 18 | Framebuffer and sysfs before DRM/KMS and netlink | No `ioctl`, so no `unsafe`; enough to define the interfaces |
| 19 | DRM/KMS through the `drm` crate, replacing the framebuffer | Current, MIT, safe API. Fork and `[patch]` it if we need changes |
| 20 | Own compositor instead of Smithay | Smithay needs C libraries, which static musl userspace avoids |
| 21 | `tiny-skia` and `fontdue` instead of Slint | Slint's royalty-free licence excludes embedded systems |
| 22 | Only `fontdue` so far, with DejaVu Sans | Rectangles and text are all the screens need |
| 23 | An application manager decides what runs and is on screen; init starts it | Only PID 1 needs to start processes as other users |
| 24 | Own dark-first design, Inter type, shapes drawn in `rd-ui` | A distinct look without a toolkit |
| 25 | Commits and redraws cover only changed areas | Software drawing cannot afford whole frames for each pointer move |
| 26 | A package is a tar archive with an Ed25519 signature appended | The signature is checked before anything parses the archive |
| 27 | Own ALSA code in `rd-alsa`, the one crate that may use `unsafe` | `libasound` is C and does not fit a static userspace. Playback needs four `ioctl` calls on a fixed structure; data goes through an ordinary `write`. Each call says why it is sound, and tests check the structure against the kernel's |
| 28 | Sound files are decoded in the audio service with `symphonia` and `symphonia-opus` (MPL-2.0) | Written in Rust, so hostile files meet no C decoder, and the service runs unprivileged. Rates above 48 kHz are averaged down |
| 29 | The browser, `rd-browser`, is built on Servo for glibc and kept on a read-only disk of its own | Servo needs C and C++ libraries and Mesa, which the static userspace of decision 4 cannot hold. It is the one exception |

Open: target ARM64 device.
