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

## What exists today (v0.1)

```text
QEMU x86-64
└── Linux kernel (Buildroot qemu_x86_64 configuration)
    └── initramfs
        └── rd-init (PID 1)          mounts /dev /proc /sys, supervises, reaps orphans
            └── rd-hello-service     prints a heartbeat every 5 s
```

| Crate | Role |
|---|---|
| `rd-common` | Constants shared across userspace |
| `rd-init` | PID 1. Linux calls are confined to `src/linux.rs` |
| `rd-hello-service` | First independent service |
| `rd-ipc-core` | IPC message types and framing ([IPC.md](IPC.md)) |
| `rd-ipc-local` | Unix socket client and server; not yet used by a service |

Buildroot also provides BusyBox and a C library in the initramfs. RustDroid binaries are static and
do not use them; they remain for debugging until an image without them is worth the work.

## Known limits of rd-init

- One hard-coded service; no configuration, dependencies or ordering.
- Fixed 2 s restart delay with no crash-loop backoff.
- No signal handling or orderly shutdown; `poweroff` and `reboot` requests are not handled.
- No security isolation: every process runs as root.

## Planned subsystems

| Area | Direction |
|---|---|
| IPC | Service manager next; Binder-compatible transport later |
| Hardware | Traits per device class, implementations per platform |
| Graphics | Smithay-based compositor prototype, Slint for first UI |
| Security | UID per app, namespaces, seccomp, SELinux, signed packages |
| Packages | Native `.rdpkg` format with signed, rollback-resistant updates |
| Android | AOSP components (ART, framework) behind a compatibility layer |
