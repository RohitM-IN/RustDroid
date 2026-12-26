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
            ├── rd-logd            console log, stamped with the caller
            ├── rd-configd         key/value system configuration
            ├── rd-eventd          publish and poll events
            ├── rd-compositor      owns screen and input; windows
            ├── rd-storaged        space on volumes
            ├── rd-netd            network interface list
            ├── rd-packaged        installs, updates and removes packages
            ├── rd-appmanager      opens applications and keeps one on screen
            ├── rd-bar             the Home bar, above everything
            ├── rd-permissiond     what each application may see
            ├── rd-dialog          asks the user, above the application
            ├── rd-hello-service   example service
            ├── rd-launcher        home screen
            ├── rd-settings        system information and theme
            ├── rd-probe           calls all of the above; used by the boot tests
            └── rd-probe-app       tries, as an application, what applications may not
```

| Crate | Role |
|---|---|
| `rd-common` | OS name and version |
| `rd-platform-api` | Kernel operations init needs, as a trait |
| `rd-platform-linux` | Linux implementation |
| `rd-init` | PID 1: service files, start order, supervision, shutdown |
| `rd-ipc-core` | Message types, framing and typed methods ([IPC.md](IPC.md)) |
| `rd-ipc-local` | Unix socket client and server |
| `rd-buffer` | Pixel buffers in memory files, shared between processes |
| `rd-interfaces` | Interface definitions shared by clients and servers |
| `rd-service` | What a service uses to publish itself and find others |
| `rd-system-services` | Service manager, log, configuration and event daemons |
| `rd-hal` | Hardware traits: display, input, storage, network |
| `rd-hal-linux` | Linux implementations over sysfs and device files |
| `rd-hal-services` | Storage and network daemons |
| `rd-compositor` | Window manager and `rustdroid.window` |
| `rd-sketch` | Drawing application, shipped as a package |
| `rd-packaged` | Package service |
| `rd-appmanager` | Application manager |
| `rd-permissiond` | Permission service |
| `rd-info` | Device info, an application that needs permissions |
| `rd-package` | Application package format and `rd-pack` ([PACKAGES.md](PACKAGES.md)) |
| `rd-ui` | Text, rectangles and windows for applications |
| `rd-apps` | Launcher and settings |
| `rd-hello-service` | Example service and probe client |

Buildroot also provides BusyBox and a C library in the initramfs. RustDroid binaries are static and
do not use them, except that `rd-probe` runs BusyBox `poweroff` in the shutdown test.

## Hardware

| Trait | Linux implementation | Limits |
|---|---|---|
| `DisplayHal` | DRM/KMS, two buffers with page flips | One screen at its preferred mode; software drawing; the whole screen is redrawn for each change |
| `InputHal` | `/dev/input/event*` through `evdev` | Keys, buttons and absolute pointers; no multi-touch or relative mice; devices are found at start |
| `StorageHal` | `statvfs` | Space only |
| `NetworkHal` | `/sys/class/net` | Read only; nothing is configured |

Only the compositor reaches the screen and input devices. It gives each event to one window: the
one pressed, or for keys the focused one.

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
call. Decisions are kept by user ID on the data partition and can be changed in Settings.

Settings is part of the system: it always runs, and is shown and hidden like an application.
Sketch ships as a package that `rd-packaged` installs at boot.

## Services

Each service is a TOML file in `/etc/rustdroid/services/`:

```toml
name = "rd-logd"
exec = "/usr/bin/rd-logd"
args = []                        # optional
after = ["rd-servicemanager"]    # optional: start order only, not readiness
uid = 901                        # required; 0 is root
devices = []                     # optional: device nodes handed to this user
data = false                     # optional: private directory /data/<name>
shared_data = "apps"             # optional: /data/apps, owned by this user, readable by all
```

A service that exits is restarted after 1 s, doubling to 30 s while it keeps failing. On
`poweroff`, `reboot` or `halt`, init sends SIGTERM in reverse start order, waits 5 s, then kills.

## Known limits

- Isolation is by user ID only: no namespaces, seccomp or SELinux yet. System services trust
  each other with configuration and events.
- Services refuse applications unless they admit them: applications may look services up, use
  windows, read the theme setting, and use what the user has permitted. This does not hide what Linux shows every process, such
  as `/sys/class/net`, free space or `/etc/rustdroid`.
- The root filesystem is in memory; only `/data` (a virtio disk) survives a reboot.
- Events are polled, and only the latest 256 are kept.
- Init supervises processes, not health: a hung service is not detected.

## Planned subsystems

| Area | Direction |
|---|---|
| IPC | Event push, per-user limits, Binder-compatible transport |
| Hardware | Traits per device class, implementations per platform |
| Graphics | Drawing and text with `tiny-skia` and `fontdue` ([DISPLAY-PLAN.md](DISPLAY-PLAN.md)) |
| Security | UID per app, namespaces, seccomp, SELinux, signed packages |
| Packages | A screen to install and remove them |
| Android | AOSP components (ART, framework) behind a compatibility layer |
