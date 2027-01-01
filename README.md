# RustDroid

An independent mobile operating system with a Rust userspace on the Linux kernel.
It is not an AOSP fork, an Android derivative or a launcher.

**Status:** 0.8 in progress. By effort it is about **12% of the way to matching AOSP**, the end goal,
and 31% of the way to 1.0, a phone usable every day. Both are rough
([how they are estimated](docs/ROADMAP.md#progress)). It runs only in the emulator (QEMU, x86-64 and
ARM64); it has not run on a real phone.

## What works today

| Area | What there is |
|---|---|
| System | Rust init and supervision, a user per service and sandboxes for the exposed ones, typed IPC, two system slots with rollback (in a virtual machine) |
| Screen | Own compositor, lock screen with PIN, home screen, status bar and quick settings, system keyboard, clipboard |
| Applications | Signed packages, sandbox, permissions, notifications, alarms, background work, file picker, media library |
| Included apps | Settings, Files, Music, Clock, Notes, Calculator, Sketch, Theme Store, web browser |
| Hardware | Touch, sound, Wi-Fi, battery and sensors, all simulated |
| Looks | Dark and light themes, wallpapers, icon packs, fonts and home screen styles |
| Developers | A Rust SDK and UI toolkit that build applications outside the workspace |

**Not there yet:** internet access for installed applications, recent apps, a real device, GPU
drawing, camera, Bluetooth, telephony, encrypted data, other languages, and running Android
applications. Several quick settings buttons only say "Work in progress".
See the [roadmap](docs/ROADMAP.md).

## Screenshots

Taken from the system running in QEMU.

### Home, lock and notifications

<table>
<tr>
<td align="center"><img src="docs/assets/home.png" width="200" alt="Home"><br>Home</td>
<td align="center"><img src="docs/assets/app-drawer.png" width="200" alt="App drawer"><br>App drawer</td>
<td align="center"><img src="docs/assets/lock-screen.png" width="200" alt="Lock screen"><br>Lock screen</td>
<td align="center"><img src="docs/assets/quick-settings.png" width="200" alt="Quick settings"><br>Quick settings</td>
</tr>
</table>

### Browser

A web browser of the system's own, written in Rust around the [Servo](https://servo.org/) engine. It
has no Chromium and no WebKit in it. It has tabs, a start page of shortcuts and recent sites, and
search through DuckDuckGo ([rd-browser](crates/rd-browser/README.md)).

<table>
<tr>
<td align="center"><img src="docs/assets/browser-start.png" width="200" alt="Browser start page"><br>Start page</td>
<td align="center"><img src="docs/assets/browser-web.png" width="200" alt="A page in the browser"><br>A page</td>
<td align="center"><img src="docs/assets/browser-tabs.png" width="200" alt="Browser tabs"><br>Tabs</td>
</tr>
</table>

It is early: there is no video or sound, and some sites do not draw. It runs in a sandbox, and is
left out of the ARM64 build.

### Home styles and themes

<table>
<tr>
<td align="center"><img src="docs/assets/home-horizon.png" width="200" alt="Horizon"><br>Horizon</td>
<td align="center"><img src="docs/assets/home-split.png" width="200" alt="Split"><br>Split</td>
<td align="center"><img src="docs/assets/home-light.png" width="200" alt="Light, mono icons"><br>Light, mono icons</td>
<td align="center"><img src="docs/assets/themes.png" width="200" alt="Theme Store"><br>Theme Store</td>
</tr>
</table>

### Apps

<table>
<tr>
<td align="center"><img src="docs/assets/music.png" width="200" alt="Music"><br>Music</td>
<td align="center"><img src="docs/assets/files.png" width="200" alt="Files"><br>Files</td>
<td align="center"><img src="docs/assets/sketch.png" width="200" alt="Sketch"><br>Sketch</td>
<td align="center"><img src="docs/assets/calculator.png" width="200" alt="Calculator"><br>Calculator</td>
<td align="center"><img src="docs/assets/clock.png" width="200" alt="Clock"><br>Clock</td>
</tr>
</table>

### Keyboard, settings and permissions

<table>
<tr>
<td align="center"><img src="docs/assets/keyboard.png" width="200" alt="Notes and the keyboard"><br>Notes and the keyboard</td>
<td align="center"><img src="docs/assets/settings.png" width="200" alt="Settings"><br>Settings</td>
<td align="center"><img src="docs/assets/settings-search.png" width="200" alt="Search in Settings"><br>Search in Settings</td>
<td align="center"><img src="docs/assets/permission.png" width="200" alt="Permission prompt"><br>Permission prompt</td>
</tr>
</table>

## Quick start

Requires Docker (Docker Desktop on Windows or macOS). Nothing else is needed on the host.

```sh
docker compose build
docker compose run --rm dev scripts/test-host.sh    # format, lint, unit tests
docker compose run --rm dev scripts/build.sh        # first run builds Linux; slow
docker compose run --rm dev scripts/qemu.sh         # boot; exit with Ctrl+A, X
docker compose run --rm dev scripts/test-qemu.sh    # automated boot and restart test
```

Also:

```sh
docker compose run --rm dev scripts/app.sh examples/gallery run    # boot with the toolkit gallery installed
docker compose run --rm dev scripts/test-changed.sh                # test only what has changed
docker compose run --rm dev scripts/test-all.sh                    # everything, before merging into main
docker compose run --rm -e RD_ARCH=aarch64 dev scripts/build.sh    # build for ARM64
```

QEMU uses `/dev/kvm`; [Building and testing](docs/BUILDING.md) says how to run without it, and with Podman.

## Layout

| Folder | Contents |
|---|---|
| [crates/](crates/) | The system: services, apps and libraries, one package each |
| [examples/](examples/) | Applications built outside the workspace |
| [board/](board/) | Kernel and image configuration for each target |
| [scripts/](scripts/) | Building, booting and testing |
| [docs/](docs/) | Design documents |

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Architecture diagrams](docs/ARCHITECTURE-DIAGRAM.md)
- Each package in [crates/](crates/) has a README saying what it is for and what is in it
- [Building and testing](docs/BUILDING.md)
- [Roadmap](docs/ROADMAP.md)
- [Features, compared with Android](docs/FEATURES.md)
- [UI toolkit, compared with Android's](docs/UI-TOOLKIT.md)
- [React Native plan](docs/REACT-NATIVE-PLAN.md)
- [Decisions](docs/DECISIONS.md)
- [IPC protocol](docs/IPC.md)
- [Application packages](docs/PACKAGES.md)
- [Themes and icon packs](docs/THEMES.md)
- [Display plan](docs/DISPLAY-PLAN.md)
- [Code structure plan](docs/STRUCTURE-PLAN.md)

## License

Apache-2.0
