# v0.4 display plan

Status: approved; all five steps done.

`rd-compositor` replaces both the display and input services. The launcher and settings are system
services (users 910 and 911) rather than applications, because only system services may ask an
application to open or change settings; example applications use 10000 and up. Text uses `fontdue`
with DejaVu Sans; `tiny-skia` was not needed.

Known limits: any application may cover any part of the screen, windows cannot be moved, and every
change redraws the whole screen.

## Goal

A launcher and a settings screen in QEMU, each a separate unprivileged process, drawn through our
own compositor and operated with a pointer.

## Decisions

### 1. Screen access: DRM/KMS through the `drm` crate

Replaces `/dev/fb0`, which cannot flip buffers or follow vsync. `drm` 0.15 exposes dumb buffers,
`set_crtc`, `page_flip` and `atomic_commit` as safe functions, so `unsafe` stays forbidden.

### 2. Compositor: our own small one, not Smithay yet

Smithay depends on C system libraries (libwayland, libinput, libudev, libgbm, libEGL and others).
That conflicts with our static musl userspace. v0.4 needs only a few full or partial screen
surfaces, software drawn.

Cost: no Wayland compatibility, and GPU acceleration stays open. Revisit for real hardware.

### 3. Drawing: `tiny-skia` and `fontdue`, not Slint yet

Slint is offered under GPLv3, a commercial licence, or a royalty-free licence that excludes
embedded systems. A phone operating system may count as embedded, and RustDroid is Apache-2.0.
`tiny-skia` and `fontdue` are permissively licensed (confirm when adding them). We also need a font
with an open licence.

Cost: we write our own buttons and lists.

## Design

```text
launcher, settings          draw into shared memory buffers
        |  IPC: create surface, commit, next event
rd-compositor               owns the screen and the input devices
        |
DRM/KMS and evdev
```

- **Buffers:** the client creates a memory file and passes it over the socket. The compositor
  copies from it with ordinary reads rather than mapping it: no `unsafe`, and a client that shrinks
  the file causes a read error, not a crash. A 1280x800 frame is 4 MB; measure before optimising.
- **IPC:** needs file descriptor passing (`rustix`, which returns owned descriptors safely).
- **Events:** a client waits in a "next event" call on a second connection.
- **Input:** the compositor reads devices itself and sends events to the focused surface only.
  This replaces `rd-inputd`, so no other process can read keys.
- **Users:** the compositor gets its own user ID and the DRM and input device nodes. Launcher and
  settings get application IDs (10000 and up), the first use of that range.

## Steps

Each ends with a QEMU test and can be committed on its own.

| Step | Work | Proof |
|---|---|---|
| 1 | DRM backend with two buffers and page flips; viewing over VNC | Screenshot matches |
| 2 | Pointer input (QEMU virtio tablet) | Injected clicks arrive with correct positions |
| 3 | Descriptor passing and shared buffers | Two processes exchange pixels |
| 4 | Compositor: surfaces, stacking, focus, input routing | Screenshot of two clients; click reaches the right one |
| 5 | Drawing and text; launcher and settings | Click opens settings and returns |

Step 1 includes viewing because QEMU currently runs without a window: you cannot see the screen
today. Docker will expose a VNC port on localhost.

## Not in v0.4

GPU acceleration, multiple screens, rotation, scaling, gestures, on-screen keyboard, Wayland.
