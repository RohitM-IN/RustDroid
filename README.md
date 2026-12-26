# RustDroid

An independent mobile operating system with a Rust userspace on the Linux kernel.
It is not an AOSP fork, an Android derivative or a launcher.

**Status:** v0.2 in development. It boots in QEMU to a Rust PID 1 that supervises system services,
which find and call each other over typed IPC. There is no graphics or application support yet.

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
- [Building and testing](docs/BUILDING.md)
- [Roadmap](docs/ROADMAP.md)
- [Decisions](docs/DECISIONS.md)
- [IPC protocol](docs/IPC.md)

## License

Apache-2.0
