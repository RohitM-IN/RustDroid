# Roadmap

| Version | Theme | Contents |
|---|---|---|
| 0.1 | Bootable foundation | Linux boot, Rust init, supervision, QEMU x86-64 |
| 0.2 | Infrastructure | IPC core and Unix socket transport, service manager, logging, configuration, events, platform API |
| 0.2.1 | Hardening | A user per service, per-user connection limit, persistent data partition |
| 0.3 | Hardware abstraction | Display, input, storage and network interfaces |
| 0.4 | Graphics | Compositor, window manager, input manager, launcher, settings |
| 0.5 | Application platform | Native runtime, lifecycle, package manager, permissions |
| 0.6 | Mobile hardware | ARM64, display, touch, Wi-Fi, audio, sensors, power |
| Later | Compatibility and production | ART and Android framework bridge, verified boot, OTA, security audits |

v0.2 is done when independent processes can register, discover and call each other through typed
interfaces.

## Before v0.6

- [ ] All five boot tests pass with the SD card and the new Files (CI on `main`)
- [ ] JPG and PNG pictures, not only BMP
- [ ] A data disk large enough to copy big files into the shared folder (now 64 MiB)

## v0.6 plan: simulated hardware

There is no physical device, so everything is built and tested in QEMU. The devices named are
the intended ones; none has been tried yet.

| Step | Contents | Simulated with |
|---|---|---|
| 1 | Audio service and a Music app | `virtio-sound`; VNC clients mostly carry no sound, so tests record to a WAV file |
| 2 | ARM64 build and boot | `qemu-system-aarch64 -machine virt`, emulated on an x86-64 host and so slower |
| 3 | Display and touch | `virtio-gpu` and `virtio-multitouch` |
| 4 | Wi-Fi | The kernel's `mac80211_hwsim` radios |
| 5 | Power and battery | The kernel's `test_power` supply |
| 6 | Sensors | The kernel's IIO dummy driver, or a service that replays recorded values |

## v0.1 release checklist

- [x] Workspace builds; format, Clippy and unit tests pass
- [x] Both executables are statically linked
- [x] Kernel and compressed initramfs are produced
- [x] QEMU boots with `rd-init` as PID 1
- [x] The service starts and prints heartbeats
- [x] Service exit is detected and the service restarts
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [ ] CI passes on GitHub

## v0.2 checklist

- [x] Typed, versioned IPC over Unix sockets
- [x] Service manager: register, discover, drop dead services
- [x] Independent processes call each other through typed interfaces
- [x] Log, configuration and event services
- [x] Platform API with a Linux implementation
- [x] Init: service files, start order, crash-loop backoff, orderly shutdown
- [x] QEMU restart and shutdown tests pass
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [ ] CI passes on GitHub

## v0.2.1 checklist

- [x] A user ID per service; shipped configuration runs none as root
- [x] Per-user connection limit
- [x] Data partition: configuration survives a reboot

## v0.3 checklist

- [x] Display, input, storage and network interfaces
- [x] Linux implementations and a service for each
- [x] QEMU tests: screen pixels and key press verified
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [ ] CI passes on GitHub

## v0.4 checklist

- [x] DRM/KMS display with page flips
- [x] Keyboard and absolute pointer input
- [x] Shared buffers between processes
- [x] Compositor: windows, stacking, focus, input routing
- [x] Launcher and settings with text
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [ ] CI passes on GitHub
