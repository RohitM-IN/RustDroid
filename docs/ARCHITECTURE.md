# Architecture

## Goal

Rebuild the capabilities of a modern mobile OS with Rust as the primary userspace language.
Android application compatibility is a long-term subsystem and must not shape native APIs.

## Principles

- Rust-first, not Rust-only. Linux-first, not Linux-dependent.
- Kernel interactions are isolated behind platform code.
- Applications never access hardware directly.
- Services are separate processes that communicate through versioned interfaces.
- Every service is testable on its own.

## Layers (target)

```text
Applications and system UI
Application framework
System services and runtime
IPC, hardware abstraction, security
Platform abstraction
Linux kernel and hardware
```

A layer depends only on layers below it. Framework crates reach services through IPC.

## What exists today

```text
QEMU x86-64
└── Linux kernel (Buildroot qemu_x86_64 configuration)
    └── initramfs
        └── rd-init (PID 1)        mounts filesystems, supervises, shuts down
            ├── rd-servicemanager  maps service names to sockets
            ├── rd-logd            logs and crashes, stamped with the caller
            ├── rd-configd         key/value system configuration
            ├── rd-eventd          publish and poll events
            ├── rd-compositor      owns screen and input; windows
            ├── rd-storaged        space on volumes
            ├── rd-netd            network interfaces and Wi-Fi
            ├── rd-powerd          the battery
            ├── rd-sensord         sensors
            ├── rd-packaged        installs, updates and removes packages
            ├── rd-appmanager      opens applications and keeps one on screen
            ├── rd-system-bars     status bar, quick settings and Home bar
            ├── rd-lockscreen      covers the screen until swiped up
            ├── rd-keyboard        the one on-screen keyboard
            ├── rd-permissiond     what each application may see
            ├── rd-dialog          asks the user, above the application
            ├── rd-health          tells the host whether the boot succeeded
            ├── rd-indexd            indexes the shared folder and SD card
            ├── rd-timed             opens applications at the times they asked for
            ├── rd-notifyd           keeps what applications have to tell the user
            ├── rd-downloadd         downloads files for applications
            ├── rd-debugd            does what the developer tool asks
            ├── rd-audiod          plays sound files
            ├── rd-hello-service   example service
            ├── rd-launcher        home screen
            ├── rd-settings        system information and theme
            ├── rd-probe           calls all of the above; used by the boot tests
            └── rd-probe-app       tries, as an application, what applications may not
```

Each crate has a `README.md` saying what is in it.

| Crate | Role |
|---|---|
| `rd-common` | OS name and version |
| `rd-platform-api` | Kernel operations init needs, as a trait |
| `rd-platform-linux` | Linux implementation |
| `rd-init` | PID 1: service files, start order, supervision, shutdown |
| `rd-ipc-core` | Message types, framing and typed methods ([IPC.md](IPC.md)) |
| `rd-ipc-local` | Unix socket client and server |
| `rd-alsa` | Sound playback through the kernel's ALSA interface; the only `unsafe` code |
| `rd-buffer` | Pixel buffers in memory files, shared between processes |
| `rd-interfaces` | Interface definitions shared by clients and servers |
| `rd-service` | What a service uses to publish itself and find others |
| `rd-system-services` | Service manager, log, configuration and event daemons |
| `rd-hal` | Hardware traits: display, input, storage, network |
| `rd-hal-linux` | Linux implementations over sysfs and device files |
| `rd-hal-services` | Storage and network daemons |
| `rd-health` | Judges the boot and reports it to the host |
| `rd-compositor` | Window manager and `rustdroid.window` |
| `rd-sketch` | Drawing application, shipped as a package |
| `rd-packaged` | Package service |
| `rd-appmanager` | Application manager |
| `rd-permissiond` | Permission service |
| `rd-sandbox` | Shuts an application in before running it |
| `rd-info` | Device info, an application that needs permissions |
| `rd-music` | Music player, shipped as a package |
| `rd-indexd` | Index of the shared files, kept up to date with inotify |
| `rd-timed` | Alarms and background work: opens or starts an application when what it asked for is due |
| `rd-notifyd` | Notifications, which the user can turn off for each application |
| `rd-downloadd` | Fetches files into the shared `Download` folder and shows how far each has got |
| `rd-debugd` | Serves the developer tool, `rdb`, over a serial port to the computer, while debugging is on |
| `rd-package` | Application package format and `rd-pack` ([PACKAGES.md](PACKAGES.md)) |
| `rd-rom` | The `.rdrom` format and `rd-rom` |
| `rd-vm` | Virtual devices with two system slots, and `rdvm` |
| `rd-sdk` | What an application is written against |
| `rd-ui` | Text, rectangles and windows for applications |
| `rd-picture` | Reading, writing and drawing pictures |
| `rd-mediad` | Media library: details and thumbnails of shared pictures and sounds |
| `rd-picker` | File picker: gives an application the one file the user chooses |
| `rd-settings-*` | The sections of Settings ([STRUCTURE-PLAN.md](STRUCTURE-PLAN.md)) |
| `rd-launcher`, `rd-system-bars`, `rd-lockscreen`, `rd-keyboard`, `rd-dialog`, `rd-settings` | The system's screens, one crate and process each |
| `rd-hello-service` | Example service |
| `rd-probe` | Programs the boot tests use |

Buildroot also provides BusyBox and a C library in the initramfs. RustDroid binaries are static and
do not use them, except that `rd-probe` runs BusyBox `poweroff` in the shutdown test.

## Hardware

| Trait | Linux implementation | Limits |
|---|---|---|
| `DisplayHal` | DRM/KMS, two buffers with page flips | One screen at its preferred mode; software drawing; the whole screen is redrawn for each change |
| `InputHal` | `/dev/input/event*` through `evdev` | Keys, buttons, absolute pointers and multi-touch screens (ten fingers); no relative mice; devices are found at start |
| `StorageHal` | `statvfs` | Space only |
| `NetworkHal` | `/sys/class/net`, DHCP and netlink | Wired `eth0` only; IPv4; applications have no network |

Only the compositor reaches the screen and input devices. It gives each event to one window: the
one pressed, or for keys the focused one.

**Fingers:** the first finger down acts as the pointer, and no pointer is drawn for it. Further
fingers go to the window it pressed. The keyboard takes two thumbs, and applications built on
`rd-sdk` can ask for pinches; the launcher and Settings follow the first finger alone.

**Motion:** the compositor grows an application into place as it opens and shrinks it away as it
closes, at up to 60 frames a second. A system window can also be slid, which is how the panel
follows a finger. Drags in `rd-sdk` applications carry on after the finger lifts.

**Gestures:** a tap or quick swipe up on the Home bar goes home, and swiping up and holding shows the
recent applications. Swiping in from either side sends the window
under the finger `Back`; the compositor holds a press at a side until it knows which it is.
Swiping down from the status bar pulls out the panel, and swiping up unlocks the lock screen.

## The system's screens

**Order:** from the bottom: home screen, applications, keyboard, dialog, system bars, lock screen, and above that an alarm or timer that is ringing.

**A ringing alarm or finished timer** shows over the lock screen, with what answers it. Only the Clock that came
with the system may ask for this, through `rustdroid.apps`, and only while on screen. While it is
there nothing else can be touched, and answering it brings the lock screen back, PIN and all.

**Lock screen:** `rd-lockscreen` covers the screen at start and when asked through
`rustdroid.lock`. It takes the keyboard focus as it appears. With a PIN set (Settings, Privacy, Screen lock), swiping up shows a keypad instead of unlocking.
The service alone holds the PIN, as a salted Argon2id hash in its data directory, and only Settings
may set it. After five wrong tries it waits 30 seconds, doubling each time up to an hour.

**Keyboard:** `rd-keyboard` draws the only one. A window asks the compositor for it, and the
compositor shows it and passes what it types to that window alone. Pressing a key does not move
the focus. The strip above the keys, where the pressed letter is shown, is seen through, and
presses there go to what is beneath.

**Clipboard:** the compositor keeps one piece of text, up to 4,096 characters, until restart. Only
the window being typed into or pressed last may read or write it, and none while locked. The
keyboard's copy and paste keys are on its symbols page. There is no text selection, so copy takes
the whole field.

**Movement:** the compositor grows an application out of the place on the home screen last
pressed and shrinks it back there. While a finger swipes up from the Home bar, `rd-system-bars`
tells the compositor how far it has come, and the application on screen is drawn with it.

**Arrivals:** `rd-system-bars` sounds and pops up a notification that was not there before,
unless its application is on screen. A button pressed is kept by `rd-notifyd` for the
application, which is opened and asks for it.

**Media controls:** `rd-audiod` keeps a short queue of the files an application hands it, and
goes through them itself, so the next song follows with the application stopped. The panel, the
lock screen and the media keys ask it to skip.

**Recent apps:** `rd-appmanager` keeps which applications were used, newest first. A swipe up
from the Home bar and holding has `rd-system-bars` show them, each with a picture the compositor draws of its
last window into a buffer. Only the system bar may ask for one.

**Notifications:** an application posts to `rd-notifyd`, which takes its ID and name from what is
installed. The panel and the lock screen list them and the status bar shows a dot. Settings turns
them off for each application. They are not kept across a restart.

## Applications

The launcher asks `rd-appmanager` to open an application. The manager has init start it, if it is
not running, and tells the compositor whose windows are in the foreground; all other application
windows are hidden. The Home bar, which nothing can cover, sends the foreground one to the
background, and it is stopped after five minutes there.

Init starts applications for the manager over a socket only the manager and root can open. It is
given an ID and nothing else: the program and user come from what is installed. Applications are
not restarted when they exit. `/data/apps` is the one part of the data partition that may hold
programs, and only the package service can write to it.

An application may see the network list or storage figures only if its manifest declares the
permission and the user allows it. It asks `rd-permissiond`, which has `rd-dialog` put the question
while the application is on screen; the network and storage services check the answer on every
call.

The question is a card over the dimmed application, which can be neither seen clearly nor touched
until it is answered. The compositor blends this window and the keyboard with what is beneath;
applications' windows are always opaque.

The dialog offers Allow always, Allow one time and Don't allow. One time lasts until the
application has been off screen for a minute, or the device restarts. After one refusal the
application may ask again; after two, only Settings can change it. Lasting decisions are kept by
user ID on the data partition.

## Browser

`rd-browser` is the one program that is not static: Servo needs glibc and Mesa. It and its
libraries are on a disk of its own, found by its serial number and mounted read only at
`/opt/browser`. It is always running, as system applications are, but **is not trusted as part of
the system**: services refuse it what they refuse applications, and it has a group of its own. It
runs in a sandbox of its own, as some services do (see below), though not the applications': it has
the network. It
saves to `/data/rd-browser`. Without the disk the launcher does not list it.

## Network

`rd-netd` asks the network for an address for `eth0` over DHCP, sets it and the route, and renews
it halfway through the lease. Init starts it as root (`network_admin = true` in its service file)
and it at once becomes its own user, keeping only the capabilities to change network settings, use
the DHCP port and choose the interface. The DNS servers are written to
`/run/rd/resolv.conf`, which `/etc/resolv.conf` points to.

With a Wi-Fi radio, `rd-netd` also starts `wpa_supplicant` on `wlan0`, which inherits its right to
configure the network, and drives it through its control socket. Networks joined are kept in
`/data/rd-netd`.

QEMU has no radio, so `RD_WIFI=1` makes two in software. Before services start, init runs
`wifi-ap.sh`, which moves the second radio and the wired port into a network namespace and bridges
them there with `hostapd`. That is the router, not part of the device, and so runs as root.

## Sandbox

Init runs every installed application through `rd-sandbox`, which as root builds a new file tree,
then drops to the application's user and starts the program:

- The tree holds only `/dev/null`, `/usr/share/rustdroid` (fonts), `/run/rd` (service sockets) and
  `/app` (the installed application), all read-only, and `/data`, the one directory it can write
  to: its own, kept on the data partition as `/data/appdata/<id>`, with nothing in it executable.
  There is no `/sys`, and no `/proc` beyond a link to the program itself, by which the stack in a crash report gets its names.
- Mount, IPC and host name namespaces of its own, and a network namespace with no interfaces in
  it. One whose manifest says `internet = true`, and whose user has not turned that off, shares
  the system's network instead, and has `/etc/hosts` and `/etc/resolv.conf`. `rd-sandbox` asks
  `rd-permissiond` before it builds the tree, and refuses the network if it cannot ask.
- Limits of 64 open files, 64 processes and 512 MiB of address space; no core dumps.
- A seccomp allowlist, with `no_new_privs`. Only Unix sockets can be made, and with `internet`
  IPv4 and IPv6 ones; without it, asking for those returns "permission denied". Any other system
  call ends the process.

An application whose manifest says `shared_files = true` also has `/shared` (`/data/shared`,
open to one group only): Sketch exports there, and Files browses and manages what is there: copy, move,
rename, delete and new folders.
Deleted files go to a hidden `.trash` folder in the same place. Files may ask the application
manager to open one of these files in Notes, which takes the path once; no other application may.
The same applications have `/sdcard` when the machine has a card: a second disk, FAT formatted,
which init mounts (`scripts/qemu.sh` makes one, filled from `dist/sdcard/`). Files alone also has
the image's `/etc` and `/usr`, read only, under `/system`.
Every such application can read and change all of it, and it is granted by installing, not asked
for; Settings shows which have it.

Saved data is limited by the quota above. What an uninstalled application saved is removed when any
application next starts, and a reinstalled one never sees it. Settings shows how much each takes:
init, which alone can look, reports sizes and nothing else.

Settings is part of the system: it always runs, and is shown and hidden like an application. Its
pages are Network & internet, Apps (permissions, force stop, uninstall), Privacy (permissions by
kind), Storage, Display (theme), Date & time and About phone, with search over all of them. Applications built
into the image cannot be uninstalled.

To add a setting, add a `Row` to the page in its section's crate; a new section is a crate of its
own. Layout, drawing and search follow from that. A page reads nothing until it is opened and is
dropped when left, only rows on screen are drawn, and each is kept once drawn. Search reads every
page once, when it is opened.
Sketch ships as a package that `rd-packaged` installs at boot.

## Logs and crashes

`rd-logd` prints each record and keeps it, with the time and the caller the kernel reports, in
`/data/rd-logd`: 512 KiB of logs and, apart from them, 128 KiB of crashes, the oldest going first.
Without a data partition they are kept in memory until the restart. Init reports each service that
ends, and each application that ends badly without being told to, from a thread of its own, so it
never waits for the log. A user's records are limited to 100 at once and then 5 a second, and one
program's crashes to 8 at once and then one in ten minutes. System services may read them in pages,
newest first; applications may not. What programs print themselves is not kept.

## Services

Each service is a TOML file in `/etc/rustdroid/services/`:

```toml
name = "rd-logd"
exec = "/usr/bin/rd-logd"
args = []                        # optional
after = ["rd-servicemanager"]    # optional: start order only, not readiness
uid = 901                        # required; 0 is root
devices = []                     # optional: device nodes handed to this user
network_admin = false            # optional: start as root to keep the right to configure the network
data = false                     # optional: private directory /data/<name>
shared_data = "apps"             # optional: /data/apps, owned by this user, readable by all
shared_files = false             # optional: may enter the shared folder and the SD card
sandbox = "mediad"               # optional: the `rd-sandbox` profile that shuts it in
```

A service that exits is restarted after 1 s, doubling to 30 s while it keeps failing. On
`poweroff`, `reboot` or `halt`, init sends SIGTERM in reverse start order, waits 5 s, then kills.

## Known limits

- The browser, `rd-mediad`, `rd-indexd`, `rd-packaged` and `rd-netd` are shut in by `rd-sandbox`, as
  `sandbox = "..."` in their service files says: each sees only the files its profile lists, and
  cannot mount, trace or load anything. Unlike an application, one may still make any other system
  call. Other system services are separated by user ID alone. System services
  trust each other with configuration and events. There is no SELinux.
- Each application has a control group of its own, with at most 384 MB of memory and 64 processes
  and threads, and 512 MB of storage by a quota for its user (Files: any amount, as what it copies
  into the shared folder counts as its own). The browser may use 1.2 GB of memory and 512 MB of
  storage. There is no process namespace, and no limit of its own on processor time.
- Services refuse applications unless they admit them: applications may look services up, use
  windows, read the theme setting, and use what the user has permitted.
- The root filesystem is in memory; only `/data` (a virtio disk) survives a reboot.
- Events are polled, and only the latest 256 are kept.
- Init supervises processes, not health: a hung service is not detected. `rd-health` judges only the
  boot: everything registered, the home screen drawn, and no service gone for a few seconds.

## Planned subsystems

| Area | Direction |
|---|---|
| IPC | Event push, per-user limits, Binder-compatible transport |
| Hardware | Traits per device class, implementations per platform |
| Graphics | Drawing and text with `tiny-skia` and `fontdue` ([DISPLAY-PLAN.md](DISPLAY-PLAN.md)) |
| Security | SELinux, control groups, process namespaces |
| Packages | A screen to install them |
| Android | AOSP components (ART, framework) behind a compatibility layer |
