# Browser (experiment)

A phone-style web browser on [Servo](https://servo.org/) 0.9.0, with tabs, a start page of
shortcuts and recent sites, and search through DuckDuckGo.

It is not part of the normal build. It needs glibc and Mesa, so it is built in its own image and
put, with its libraries (about 340 MB), on a data partition of its own.

From the repository root, in PowerShell:

```powershell
docker compose build
docker compose run --rm dev scripts/build.sh
docker build -t rustdroid-servo experiments/servo
docker run --rm -v "${PWD}:/src" -v rustdroid-servo:/work/servo -w /src/experiments/servo -e CARGO_HOME=/work/servo/cargo rustdroid-servo bash image.sh dist/browser-data.img
docker compose run --rm -e RD_VNC=1 -e RD_MEMORY=2048 -e RD_SD_DISK=none -e RD_DATA_DISK=dist/browser-data.img --publish 127.0.0.1:5999:5900 dev scripts/qemu.sh
```

Then point a VNC viewer at `localhost:5999`.

Short of being a real application:

- **It browses the web unprotected.** It runs outside the application sandbox, as a system
  application, and can write to its own program directory. Use it in the emulator only.
- It starts with the system and waits; the engine is only loaded when it is first opened.
- Some sites do not draw: github.com stays blank below its header.
- The keyboard can cover the field being typed in.
