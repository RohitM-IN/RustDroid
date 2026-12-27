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

- [x] All five boot tests pass with the SD card and the new Files (CI on `main`)
- [x] JPG and PNG pictures, not only BMP
- [x] A data disk large enough to copy big files into the shared folder (now 1 GiB)

## Virtual ROM flashing

After the list above and before v0.6. A new system is installed into the inactive one of two
slots, booted, and dropped for the old one if it does not come up. It runs in Docker on x86-64;
ARM64 is the last step of v0.6.

| Step | Contents |
|---|---|
| 1 | Done: `rd-health` reports a successful boot to the host over `virtio-serial`, once everything has started and stayed up |
| 2 | Done: a `.rdrom` file: manifest, kernel and initramfs. The manifest holds the SHA-256 of each file and is signed with Ed25519, as packages are |
| 3 | Done: `rdvm create` and `flash`: two slots, and a device state written atomically |
| 4 | Done: `rdvm boot` and `rollback`: a new slot is kept only after a successful boot, and dropped after two failed attempts |
| 5 | Done: the data disk is copied before the first boot of a new slot, so that rollback can restore what the old system can read |

- Flashing keeps the data disk. It overwrites the inactive slot, so after a successful upgrade the
  next flash replaces the older system, and the running one is what there is to fall back to.
- Slot selection is done on the host. It tests the workflow, and does not stand for a bootloader.

## v0.6 plan: simulated hardware

There is no physical device, so everything is built and tested in QEMU. The devices named are
the intended ones; none has been tried yet.

| Step | Contents | Simulated with |
|---|---|---|
| 1 | Done: an audio service and a Music app, for the common sound formats | `virtio-sound`; VNC clients mostly carry no sound, so tests record to a WAV file |
| 2 | Display and touch | `virtio-gpu` and `virtio-multitouch` |
| 3 | Wi-Fi | The kernel's `mac80211_hwsim` radios |
| 4 | Power and battery | The kernel's `test_power` supply |
| 5 | Sensors | The kernel's IIO dummy driver, or a service that replays recorded values |
| 6 | ARM64 build and boot | `qemu-system-aarch64 -machine virt`, emulated on an x86-64 host and so slower |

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
