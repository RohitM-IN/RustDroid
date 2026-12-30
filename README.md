# RustDroid

An independent mobile operating system with a Rust userspace on the Linux kernel.
It is not an AOSP fork, an Android derivative or a launcher.

**Status:** v0.5. It boots in QEMU to a lock screen, and swiping up shows a home screen with a settings app, drawn
by its own compositor. It has a web browser, notifications with quick settings, a system keyboard and a clipboard, on a Rust userspace with per-service users and typed IPC. Signed application packages can be installed, run in a sandbox and
ask for permissions. A small SDK builds them outside the workspace
([Application packages](docs/PACKAGES.md#writing-one)). It runs only in the emulator.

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
<td align="center"><img src="docs/assets/browser-web.png" width="200" alt="servo.org in the browser"><br>A page from the web</td>
<td align="center"><img src="docs/assets/browser-tabs.png" width="200" alt="Browser tabs"><br>Tabs</td>
</tr>
</table>

It is early: there is no video or sound, some sites do not draw, and it is not yet sandboxed.

### Home styles and themes

<table>
<tr>
<td align="center"><img src="docs/assets/home-horizon.png" width="200" alt="Horizon"><br>Horizon</td>
<td align="center"><img src="docs/assets/home-split.png" width="200" alt="Split"><br>Split</td>
<td align="center"><img src="docs/assets/home-light.png" width="200" alt="Light, mono icons"><br>Light, mono icons</td>
<td align="center"><img src="docs/assets/themes.png" width="200" alt="Themes"><br>Themes</td>
</tr>
</table>

### Apps

<table>
<tr>
<td align="center"><img src="docs/assets/music.png" width="200" alt="Music"><br>Music</td>
<td align="center"><img src="docs/assets/files.png" width="200" alt="Files"><br>Files</td>
<td align="center"><img src="docs/assets/sketch.png" width="200" alt="Sketch"><br>Sketch</td>
<td align="center"><img src="docs/assets/calculator.png" width="200" alt="Calculator"><br>Calculator</td>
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
- [Display plan](docs/DISPLAY-PLAN.md)
- [Code structure plan](docs/STRUCTURE-PLAN.md)

## License

Apache-2.0
