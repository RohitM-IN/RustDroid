# Security plan

From a first pass over the code on 31 December 2026. It was not a full audit: the signature code,
Wi-Fi handling and `unsafe` Rust have not been reviewed in detail.

| Step | Contents | Status |
|---|---|---|
| 1a | The browser is not part of the system: no system calls on services, and not in the services' group | Done |
| 1b | The browser runs in a sandbox of its own | Done |
| 2 | System services that read outside data are confined: `rd-mediad`, `rd-indexd`, `rd-netd`, `rd-packaged` | Done |
| 3 | Kernel hardening: no `/dev/mem` or loadable modules, memory protections on | Done |
| 4 | Checks in CI: known flaws in dependencies, and fuzzing of the package, picture and sound readers | |
| 5 | Limits on the storage, memory and processor time an application may use | |
| 6 | Before a real phone: PIN on the lock screen, encrypted data, verified boot | |

Step 6 overlaps [v0.10](ROADMAP.md). Verified boot can only be partly built without a real device.
