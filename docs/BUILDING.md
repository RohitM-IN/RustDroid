# Building and testing

## Environment

Everything runs in the container defined by [docker/Dockerfile](../docker/Dockerfile):
Ubuntu 24.04, stable Rust, Buildroot 2026.02.3 and QEMU. CI uses the same image.

Build output (Cargo target, Buildroot tree, downloads) lives in the `work` Docker volume, because
Buildroot needs a case-sensitive Linux filesystem. Only final artifacts are written to `dist/`.

## Commands

Prefix each with `docker compose run --rm dev`.

| Command | Does |
|---|---|
| `scripts/test-host.sh` | Format, Clippy, unit tests, static-link check |
| `scripts/build.sh` | Builds userspace, kernel and initramfs |
| `scripts/qemu.sh` | Boots on the serial console (exit: Ctrl+A, X) |
| `scripts/test-qemu.sh restart` | 60 s boot test: calls between services, crash recovery |
| `scripts/test-qemu.sh shutdown` | Boot test ending in an orderly power off |
| `scripts/test-qemu.sh persist` | Two boots: configuration and an installed package survive |
| `scripts/test-qemu.sh hardware` | Uses the launcher, settings, applications, permission dialog, notifications, lock screen, clipboard, saved state and sandbox through QMP, in five parts run side by side (`hardware-look`, `-permissions`, `-apps`, `-system`, `-background`); saves screenshots to `dist/screens/` |
| `scripts/test-changed.sh` | What to run while working: Clippy and unit tests for the crates changed since the last push, and the boot tests that reach them. `--list` shows the choice |
| `scripts/test-all.sh` | The host checks, a build and every boot test but `soak`; for merging into `main` |
| `scripts/audit.sh` | Checks every package used for known security flaws |
| `scripts/fuzz.sh` | Feeds damaged files to the package, picture and sound readers; needs nightly Rust |
| `scripts/test-qemu.sh sdk` | Builds [examples/tally](../examples/tally/), boots with it installed and uses it |
| `scripts/test-qemu.sh gallery` | Builds [examples/gallery](../examples/gallery/) and opens every place, page and dialog in it, some in the light theme too |
| `scripts/test-qemu.sh browser` | Opens the browser, loads a page of its own, and opens and closes a tab |
| `scripts/test-qemu.sh lock` | Sets a PIN in Settings, and checks that only that PIN unlocks the screen |
| `scripts/rom.sh` | Packs the built system into a signed `dist/rustdroid.rdrom` ([rd-rom](../crates/rd-rom/README.md)) |
| `scripts/rdvm.sh` | Flashes and boots virtual devices with two slots ([rd-vm](../crates/rd-vm/README.md)) |
| `scripts/flash-test.sh` | Flashes good and broken systems and checks what the device falls back to |
| `scripts/test-qemu.sh touch` | Pinches a picture in Files on the simulated touch screen |
| `scripts/test-qemu.sh audio` | Plays a tone inside the system and checks the recording of the sound card |
| `scripts/test-qemu.sh music` | Uses the Music application on screen |
| `scripts/app.sh DIR [run]` | Builds and packs an application, and boots with it ([PACKAGES.md](PACKAGES.md#writing-one)) |
| `scripts/test-qemu.sh soak` | 10 min stability test |

The data disk, `dist/rustdroid-data.img`, is 1 GiB; `RD_DATA_SIZE` names another size. It keeps its
contents between boots, and an older, smaller one is grown in place. Delete it to start afresh.

VNC carries no sound. On Windows, with TightVNC installed, `scripts\run.bat`
(or `python scripts/run.py`) boots the machine, opens its screen and plays its sound.

With QEMU for Windows installed (8.2 or newer), `scripts\run.bat --native` boots in QEMU's own
window instead: no VNC, sound straight from QEMU, and Windows' own virtualisation where the
Windows Hypervisor Platform feature is on. Docker still builds the system and makes the disks
ready. `--scale` sets the window's size. Close the window to exit.

Sound is thrown away. `RD_AUDIO_OUT=dist/sound.wav` records what is played into that file, which is
complete once the machine has powered off.

`scripts/qemu.sh` also gives the machine an SD card, `dist/rustdroid-sdcard.img` (FAT). Before
each boot it is synced with `dist/sdcard/`: what is new or changed on either side is copied to the
other, and a file changed on both is kept twice. Deletions are not synced, and hidden files stay
where they are. The card's size is fixed when it is made (what the folder holds plus 64 MiB);
delete the image to make a larger one. `RD_SD_DISK=none` boots without a card. After pulling a
change to `docker/Dockerfile`, run `docker compose build`.

`scripts/build.sh` uses 8 parallel jobs; override with `-e JOBS=4` on `docker compose run` if
Docker runs out of memory.

CI runs the host checks and the `restart`, `shutdown` and `persist` boot tests. `hardware` and
`sdk` are slow and run only for a pull request into `main`, or on request with
`gh workflow run CI --ref <branch>`.

Work goes into `dev`; `main` takes it through a pull request, which runs everything.

## Speed

QEMU uses hardware virtualisation (`/dev/kvm`), which Docker Desktop on Windows provides. Without
it, QEMU emulates the processor and the system is about ten times slower.

- On a host without `/dev/kvm` (macOS, or virtualisation off), set `RD_KVM=/dev/null`.
- If QEMU warns that `/dev/kvm` is not usable, set `RD_KVM_GID` to the group that owns it:
  `stat -c %g /dev/kvm`.

## ARM64

`RD_ARCH=aarch64` builds for ARM64 and boots it on QEMU's `virt` machine:

```sh
docker compose run --rm -e RD_ARCH=aarch64 dev scripts/build.sh
docker compose run --rm -e RD_ARCH=aarch64 dev scripts/qemu.sh
docker compose run --rm -e RD_ARCH=aarch64 dev scripts/test-qemu.sh restart
```

The same variable works with `scripts/app.sh`. The build has its own Buildroot tree, and its
files are `dist/rustdroid-aarch64-*`, so it lives beside the x86-64 one. On an x86-64 computer the
processor is emulated, which is slower. The web browser is not built for ARM64 yet, and
`scripts/rom.sh` and `scripts/run.py` handle x86-64 only. No real ARM64 device has been tried.

## Network

The machine gets an address from QEMU and reaches the internet through this computer. It can also
reach this computer (`10.0.2.2`) and the local network; `RD_RESTRICT=on` prevents both, and the
boot tests set it.

## Simulated Wi-Fi

`RD_WIFI=1` takes the wired interface away from the system and puts it behind a pretend access
point. In Settings, under Network & internet, join `RustDroid` with the password `rustdroid`.
There is also a hidden WPA3 network, `attic`, with the same password, for Add network.

```sh
docker compose run --rm -e RD_WIFI=1 -e RD_VNC=1 --publish 127.0.0.1:5999:5900 dev scripts/qemu.sh
```

`RD_WIFI=1 python scripts/run.py` does the same. Without it there are no radios.

## Seeing the screen

```sh
docker compose run --rm -e RD_VNC=1 --publish 127.0.0.1:5999:5900 dev scripts/qemu.sh
```

Then point a VNC viewer at `localhost:5999`. A mouse reaches the system as a pointer: VNC and
QEMU's window carry one, so two-finger gestures can only be tried through QMP, as the touch test
does. It starts locked: drag upwards to unlock. The home screen offers Settings and Sketch, with a Home bar along the bottom. There is no password, so keep the port bound to
`127.0.0.1`.

## Build time

Buildroot uses a prebuilt Bootlin cross-toolchain and `ccache`, so it compiles only the kernel,
BusyBox and a few host tools. Changing the Buildroot configuration restarts its tree, with `ccache`
keeping most compiled objects.

## Output

- `dist/rustdroid-kernel`
- `dist/rustdroid-initramfs.cpio.gz`
- `dist/rustdroid-browser.img`, the web browser; `RD_BROWSER=0` leaves it out of a build
- `dist/rustdroid.rdrom`, from `scripts/rom.sh`: all of the above in one signed file, for flashing
- `dist/qemu-*.log`

## Clean rebuild

`docker compose down --volumes` deletes the `work` volume, including downloads. Remove `dist/` too.

## Editing on Windows

Native `cargo check` and `cargo test` need the MSVC build tools with the Windows C++ libraries
(without them, linking fails on `msvcrt.lib`). Linux-only code is compiled out natively.
Use `scripts/test-host.sh` in the container as the real check.

## Prebuilt image

Compiling Linux takes most of a first build. `docker/prebuilt.Dockerfile` makes an image with it
already done, and CI pulls it from `rohitmin/rustdroid-dev:prebuilt`. Push it by hand whenever
`docker/` or `board/` changes; until then CI keeps using the old tools and rebuilds what differs.

```sh
scripts/image.sh
docker build -f docker/prebuilt.Dockerfile -t rohitmin/rustdroid-dev:prebuilt .
docker login
docker push rohitmin/rustdroid-dev:prebuilt
```

## The developer tool

`rdb` does for RustDroid what `adb` does for Android. It talks to a running system over a virtual
serial port, which like a cable reaches only the computer running the emulator.

```sh
# In the container that runs the emulator (`docker ps` names it).
docker exec -it CONTAINER cargo run -q -p rd-debug --bin rdb -- list
# Or from the computer itself, with Rust installed: publish the port when starting.
docker compose run --rm -e RD_DEBUG=tcp:0.0.0.0:5555 --publish 127.0.0.1:5555:5555 dev scripts/qemu.sh
cargo run -p rd-debug --bin rdb -- -s 127.0.0.1:5555 list
```

| Command | Does |
|---|---|
| `info` | Says what the device runs |
| `list`, `install FILE`, `uninstall ID` | Lists, installs or updates, and removes applications |
| `start ID`, `stop ID` | Opens one, or forces it to stop |
| `logcat`, `logcat -f`, `crashes` | Reads the log, follows it, and lists what ended when it should not have |
| `ls`, `push FILE [PATH]`, `pull PATH [FILE]` | Lists and copies shared files |

Settings > About phone shows the same log and crash reports on the device.

The log holds what programs send to the log service. What they print goes to the console only.
There is no shell.

It works only while **Settings > About phone > Debugging** is on. It is off unless the system's
configuration says otherwise, which the emulator's does. Whoever reaches the port then is not
asked to prove anything, so publish it to `127.0.0.1` only. `RD_DEBUG=none` leaves the port out.

## Disk space

Build the image with `scripts/image.sh`, run on this computer. It builds and then removes the
untagged images of this project that the build replaced.

The containers keep the crates, the compiler cache, downloads and all build output in the `work`
volume, which every run mounts again. The unit tests' output is what grows: `scripts/build.sh` and
the test scripts remove it once it is over 8 GB (`RD_CACHE_GB`).
```
