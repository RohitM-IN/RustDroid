# RustDroid

An independent mobile operating system with a Rust userspace on the Linux kernel.
It is not an AOSP fork, an Android derivative or a launcher.

**Status:** v0.5. It boots in QEMU to a lock screen, and swiping up shows a home screen with a settings app, drawn
by its own compositor. It has notifications, a system keyboard and a clipboard, on a Rust userspace with per-service users and typed IPC. Signed application packages can be installed, run in a sandbox and
ask for permissions. A small SDK builds them outside the workspace
([Application packages](docs/PACKAGES.md#writing-one)). It runs only in the emulator.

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
- Each package in [crates/](crates/) has a README saying what it is for and what is in it
- [Building and testing](docs/BUILDING.md)
- [Roadmap](docs/ROADMAP.md)
- [Features, compared with Android](docs/FEATURES.md)
- [Decisions](docs/DECISIONS.md)
- [IPC protocol](docs/IPC.md)
- [Application packages](docs/PACKAGES.md)
- [Display plan](docs/DISPLAY-PLAN.md)
- [Code structure plan](docs/STRUCTURE-PLAN.md)

## License

Apache-2.0
