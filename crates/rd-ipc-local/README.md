# rd-ipc-local

Carries `rd-ipc-core` messages over Unix sockets, including open files sent with them.

| File | Contents |
|---|---|
| `src/client.rs` | Connecting and calling |
| `src/server.rs` | Listening, connection limits, and who is calling as the kernel reports it |
| `src/files.rs` | Passing open files |
| `tests/transport.rs` | Tests over real sockets |
