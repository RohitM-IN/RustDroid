# v0.5 application platform plan

Status: decisions accepted; steps 1 to 6 done; step 7 not started. Done first: the visual design, a portrait 720x1440
screen, redrawing of changed areas only, drag events, and the Sketch app in place of the demo windows.

## Goal

Someone outside this repository can write a Rust app, package it, install it, open it from the
launcher and remove it, without the app being able to harm the system or other apps.

## What has to change first

v0.4 assumes every process was shipped by us:

- Any process can read configuration, events, the network list and storage figures.
- `/data` is mounted `noexec`, so an installed program could not run.
- Only init starts processes, from files built into the image.
- Four apps at their 16-connection limit would fill a service's 64.
- Any app can cover the whole screen and imitate the launcher.

## Decisions to confirm

| # | Proposal | Alternative and why not |
|---|---|---|
| 1 | Apps are static native Rust executables | WebAssembly: stronger sandbox, but needs a runtime and a second API |
| 2 | A package is a tar file with `manifest.toml`, the program and assets, plus an Ed25519 signature (`ed25519-dalek`) | Our own container format: more code, no benefit |
| 3 | Self-signed developer keys; an update must use the same key as the installed app | A central authority: there is no store to run one |
| 4 | Init keeps starting every process, and accepts start and stop requests from the app manager only | App manager running as root: a second privileged process |
| 5 | One full-screen app at a time, under a system bar the app cannot cover | Free windows: allows imitation, and phones do not need them |
| 6 | Permissions are granted when first used, asked by a system dialog | All at install: users do not read them |
| 7 | Sandbox: own user, then a seccomp filter (`seccompiler`) | SELinux now: large; worth it for real devices |

## Design

```text
launcher ── open ──> rd-apps-manager ── start/stop ──> rd-init ──> app (own user)
settings ── install/remove ──> rd-packaged ──> /data/apps/<id>/   (read-only to the app)
app ──> service ──> asks rd-permissiond: may this user do that?
```

- **Identity:** the package service gives each installed app a user ID from 10000 and records it on
  `/data`. Services identify callers by the kernel-reported user ID, as now.
- **Lifecycle:** stopped, foreground, background. The app receives a window event when it moves
  between the last two, and is stopped after a time in the background.
- **Storage:** programs in a separate executable area of `/data`; each app's private data stays
  `noexec`.
- **Permissions:** first set is `network-state` and `storage-info`. Input and screen access are not
  grantable.

## Steps

Each ends with tests and can be committed on its own.

| Step | Work | Proof |
|---|---|---|
| 1 | Limit services to system callers by default; per-app connection and surface limits | A test app is refused |
| 2 | Package format and `rd-pack` tool to build, sign and verify | Tampered and hostile archives are rejected |
| 3 | Package service: install, update, remove, list | Survives a reboot; interrupted install leaves nothing behind |
| 4 | Start and stop through init; app manager; launcher lists installed apps; system bar with Home | Install, open, leave and reopen an app |
| 5 | Permission service, dialog and settings page | Denied, then allowed, then revoked |
| 6 | Sandbox for apps: seccomp filter, own file tree and namespaces, limits | A forbidden system call ends the app, and nothing else |
| 7 | Sample app built outside the workspace against a small SDK crate | It installs and runs |

Demo apps and the `ui.open` event go away in step 4.

## Not in v0.5

An app store, downloading over a network (none is configured yet), background services and
notifications for apps, shared files between apps, and Android APKs.
