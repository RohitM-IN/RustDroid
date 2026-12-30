# Security plan

From a first pass over the code on 31 December 2026. It was not a full audit: the signature code,
Wi-Fi handling and `unsafe` Rust have not been reviewed in detail.

| Step | Contents | Status |
|---|---|---|
| 1a | The browser is not part of the system: no system calls on services, and not in the services' group | Done |
| 1b | The browser runs in a sandbox of its own | Done |
| 2 | System services that read outside data are confined: `rd-mediad`, `rd-indexd`, `rd-netd`, `rd-packaged` | Done |
| 3 | Kernel hardening: no `/dev/mem` or loadable modules, memory protections on | Done |
| 4 | Checks in CI: known flaws in dependencies, and fuzzing of the package, picture and sound readers | Done: `scripts/audit.sh`, `scripts/fuzz.sh`, run weekly |
| 5 | Limits on the storage, memory and processor time an application may use | Done: 384 MB of memory, 64 tasks and 512 MB of storage for an application |
| 6 | Before a real phone: PIN on the lock screen, encrypted data, verified boot | |

Step 6 overlaps [v0.10](ROADMAP.md). Verified boot can only be partly built without a real device.

## Found by these checks

- The browser uses two packages with medium-severity flaws, `cookie` and `libsqlite3-sys`. Servo
  0.9.0, the newest release, pins both. `scripts/audit.sh` lets these two through.
- `symphonia` 0.6.1 overflows on a WAV file with a great many channels. It does no harm as built,
  without overflow checks, and has not been reported to its authors.
