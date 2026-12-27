# rd-init

The first program (PID 1). It mounts filesystems, starts and supervises services, starts applications for the application manager, and shuts down.

| File | Contents |
|---|---|
| `src/main.rs` | Entry point |
| `src/run.rs` | The main loop: supervise, then shut down |
| `src/boot.rs` | The steps of starting up |
| `src/config.rs` | Service files and the order to start them |
| `src/supervisor.rs` | Keeping services running and stopping them |
| `src/report.rs` | Telling the log service what has crashed |
| `src/control.rs` | The socket the application manager starts and stops applications through |

Service files are in `board/qemu-x86_64/rootfs-overlay/etc/rustdroid/services/`.
